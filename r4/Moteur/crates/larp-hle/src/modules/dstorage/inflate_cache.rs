//! Short-lived working set for ordinary zlib requests. Changing the camera can
//! repeatedly request the same compressed blocks, even when the file data is
//! already in the OS cache. BCPack uses the separate persistent store.
use super::{HRESULT, MEMORY_SOURCE, Request, Scratch, SourceBytes, ZLIB};
use std::collections::{HashMap, VecDeque};
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
use std::sync::{Arc, Mutex, OnceLock};

mod c30_io;

const SHARDS: usize = 16;
const MIB: usize = 1 << 20;
const MAX_ENTRIES: usize = 4096;
const MAX_RECORD_BYTES: usize = 4 * MIB;

// C29 is opt-in. Only an unshared allocation from an already evicted
// entry can be recycled. Never recycle the mapping or skip an inflate.
const C29_MAX: usize = 64 * 1024;
thread_local! {
    static C29_SPARE: std::cell::Cell<Vec<u8>> = const { std::cell::Cell::new(Vec::new()) };
}

fn c29_io() -> bool {
    static IO: OnceLock<bool> = OnceLock::new();
    *IO.get_or_init(|| {
        let on = std::env::var("LARP_HNH_C29_IO").as_deref() == Ok("1");
        if on {
            tracing::info!("hnh c29 io=1 zlib spare enabled on first cache miss");
        }
        on
    })
}

// RC2 isolates cache indexing from RC1 buffer recycling. Consult settings
// only at the first eligible request, outside the shard mutex.
fn c29_cache_isolated(request: Option<&str>, submit: Option<&str>, conflict: bool) -> bool {
    request == Some("1") && matches!(submit, None | Some("cpu" | "off")) && !conflict
}

fn c29_cache() -> bool {
    static ENABLED: OnceLock<bool> = OnceLock::new();
    *ENABLED.get_or_init(|| {
        let request = std::env::var("LARP_HNH_C29_CACHE").ok();
        if request.as_deref() != Some("1") {
            return false;
        }
        let conflict = [
            "LARP_HNH_C29_IO", "LARP_HNH_C29_PREP", "LARP_HNH_C29_THIN",
            "LARP_HNH_C29_PSO", "LARP_HNH_C29_MEMORY", "LARP_HNH_C29_FEED",
            "LARP_HNH_C29_INDEX", "LARP_HNH_C29_PIPE", "LARP_HNH_C29_QUEUE", "LARP_HNH_C29_STREAM", "LARP_HNH_C29_UPLOAD", "LARP_HNH_C29_RETURN", "LARP_HNH_C29_STORAGE", "LARP_HNH_C29_DISPATCH", "LARP_HNH_C29_FLOW",  "LARP_HNH_C27_PARTS",
            "LARP_HNH_C27_THIN_DRAIN", "LARP_HNH_C27_DRAIN", "LARP_HNH_C27_BOUND",
            "LARP_HNH_C27_OWNER_FILTER",
        ].iter().any(|name| !matches!(std::env::var(name).ok().as_deref(), None | Some("" | "0" | "off")));
        let on = matches!(std::env::var("LARP_HNH_C27_CPU_MASK").ok().as_deref(), None | Some("63")) && c29_cache_isolated(
            request.as_deref(),
            std::env::var("LARP_HNH_C26_SUBMIT").ok().as_deref(),
            conflict,
        );
        tracing::info!("hnh c29 cache enabled={}", on);
        on
    })
}

fn c29_take(size: usize, pressure: bool) -> Option<Vec<u8>> {
    let spare = C29_SPARE.try_with(|slot| slot.take()).ok()?;
    // Keep the same cache charge as vec![0; size]. A short prior decode,
    // a size change or a pressure transition always takes the ordinary path.
    (!pressure && size != 0 && spare.len() == size && spare.capacity() == size).then_some(spare)
}

fn c29_offer(old: Arc<Vec<u8>>, pressure: bool) {
    if !pressure && old.capacity() <= C29_MAX && old.len() == old.capacity()
        && let Ok(spare) = Arc::try_unwrap(old)
    {
        let _ = C29_SPARE.try_with(|slot| slot.set(spare));
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Source {
    File {
        generation: u64,
        offset: u64,
        bytes: u32,
    },
    Memory([u8; 32]),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
struct Key {
    source: Source,
    size: u32,
}

#[derive(Default)]
struct Shard {
    used: usize,
    order: VecDeque<Key>,
    data: HashMap<Key, (Arc<Vec<u8>>, bool)>,
}

impl Shard {
    fn get(&mut self, key: &Key) -> Option<Arc<Vec<u8>>> {
        let (value, used) = self.data.get_mut(key)?;
        *used = true;
        Some(value.clone())
    }

    // A lower target never forces a whole shard to be drained in one
    // request. Inspect two entries at most, honour the existing reference
    // bit and spare buffers in active use. Free the victim outside the lock.
    fn trim_cold(&mut self, target: usize) -> Option<Arc<Vec<u8>>> {
        if self.used <= target {
            return None;
        }
        for _ in 0..self.order.len().min(2) {
            let key = self.order.pop_front()?;
            let Some((value, hit)) = self.data.get_mut(&key) else { continue };
            if std::mem::take(hit) || Arc::strong_count(value) > 1 {
                self.order.push_back(key);
                continue;
            }
            let (old, _) = self.data.remove(&key)?;
            self.used -= old.capacity();
            return Some(old);
        }
        None
    }

    // Second chance for frequently zoomed assets. A scan of unrelated world
    // data should evict cold entries first. One order entry per live key.
    fn insert(&mut self, key: Key, value: Arc<Vec<u8>>, budget: usize) {
        self.insert_with(key, value, budget, drop);
    }

    fn insert_with(&mut self, key: Key, value: Arc<Vec<u8>>, budget: usize,
                   mut evicted: impl FnMut(Arc<Vec<u8>>)) {
        let cost = value.capacity();
        if cost > budget || self.data.contains_key(&key) {
            return;
        }
        while self.used + cost > budget || self.order.len() >= MAX_ENTRIES {
            let Some(old) = self.order.pop_front() else {
                return;
            };
            if let Some((_, referenced)) = self.data.get_mut(&old)
                && std::mem::take(referenced)
            {
                self.order.push_back(old);
                continue;
            }
            if let Some((old, _)) = self.data.remove(&old) {
                self.used -= old.capacity();
                evicted(old);
            }
        }
        self.order.push_back(key);
        self.used += cost;
        self.data.insert(key, (value, false));
    }

    // RC2: look up each clock victim only once. The clock moves exactly as
    // in the reference code. A normal insertion can unlink a live reader's
    // entry (the reader owns its Arc); a pressure trim must skip it.
    fn c29_pop(&mut self, key: Key, protect_readers: bool) -> Option<Arc<Vec<u8>>> {
        let std::collections::hash_map::Entry::Occupied(mut entry) = self.data.entry(key) else {
            return None;
        };
        let (value, hit) = entry.get_mut();
        if std::mem::take(hit) || (protect_readers && Arc::strong_count(value) > 1) {
            self.order.push_back(key);
            return None;
        }
        let (old, _) = entry.remove();
        self.used -= old.capacity();
        Some(old)
    }

    fn c29_trim(&mut self, target: usize) -> Option<Arc<Vec<u8>>> {
        if self.used > target {
            for _ in 0..self.order.len().min(2) {
                let key = self.order.pop_front()?;
                if let Some(old) = self.c29_pop(key, true) {
                    return Some(old);
                }
            }
        }
        None
    }

    fn c29_insert(&mut self, key: Key, value: Arc<Vec<u8>>, budget: usize) {
        self.insert_indexed_with(key, value, budget, drop);
    }

    fn insert_indexed_with(
        &mut self,
        key: Key,
        value: Arc<Vec<u8>>,
        budget: usize,
        evicted: impl FnMut(Arc<Vec<u8>>),
    ) {
        self.admit_indexed(key, value.capacity(), || value, budget, evicted);
    }

    // A racing decoder may have inserted this key during I/O. Acquire
    // the extra Arc reference only once the insertion is known to succeed.
    #[inline]
    fn admit_indexed(
        &mut self,
        key: Key,
        cost: usize,
        value: impl FnOnce() -> Arc<Vec<u8>>,
        budget: usize,
        mut evicted: impl FnMut(Arc<Vec<u8>>),
    ) {
        if cost > budget {
            return;
        }
        if self.used + cost <= budget && self.order.len() < MAX_ENTRIES {
            // No eviction needed. Checking for a duplicate and inserting
            // share the same probe even if another decoder won the race.
            if let std::collections::hash_map::Entry::Vacant(slot) = self.data.entry(key) {
                slot.insert((value(), false));
                self.order.push_back(key);
                self.used += cost;
            }
            return;
        }
        // Check before evicting. Never exceed the byte or entry ceiling,
        // even transiently, and never evict for a concurrent duplicate.
        if self.data.contains_key(&key) {
            return;
        }
        while self.used + cost > budget || self.order.len() >= MAX_ENTRIES {
            let Some(old) = self.order.pop_front() else { return };
            if let Some(victim) = self.c29_pop(old, false) {
                evicted(victim);
            }
        }
        self.order.push_back(key);
        self.used += cost;
        self.data.insert(key, (value(), false));
    }
}

#[cfg(test)]
mod c29_cache_tests {
    use super::*;

    fn k(i: u64) -> Key {
        let source = if i % 2 == 0 {
            Source::File { generation: i, offset: (i % 5) * 4096, bytes: 1200 }
        } else {
            Source::Memory([i as u8; 32])
        };
        Key { source, size: 32 + (i % 13) as u32 }
    }

    fn equal(a: &Shard, b: &Shard) {
        assert_eq!(a.used, b.used);
        assert_eq!(a.order, b.order);
        assert_eq!(a.data, b.data);
        assert_eq!(b.data.len(), b.order.len());
        assert_eq!(b.used, b.data.values().map(|(v, _)| v.capacity()).sum::<usize>());
    }

    #[test]
    fn c29_cache_switch_is_exclusive() {
        assert!(c29_cache_isolated(Some("1"), Some("cpu"), false));
        assert!(c29_cache_isolated(Some("1"), None, false));
        assert!(!c29_cache_isolated(None, None, false));
        assert!(!c29_cache_isolated(Some("0"), Some("cpu"), false));
        assert!(!c29_cache_isolated(Some("1"), Some("auto"), false));
        assert!(!c29_cache_isolated(Some("1"), Some("cpu"), true));
    }

    #[test]
    fn c29_cache_two_chances_and_live_reader() {
        let mut a = Shard::default();
        let mut b = Shard::default();
        for i in 0..4 {
            a.insert(k(i), Arc::new(vec![i as u8; 32]), 128);
            b.c29_insert(k(i), Arc::new(vec![i as u8; 32]), 128);
        }
        let readers = (a.get(&k(0)).unwrap(), b.get(&k(0)).unwrap());
        assert_eq!(a.get(&k(1)), b.get(&k(1)));
        assert_eq!(a.trim_cold(60), b.c29_trim(60));
        assert_eq!(b.used, 128);
        for _ in 0..4 {
            assert_eq!(a.trim_cold(0), b.c29_trim(0));
            equal(&a, &b);
        }
        assert_eq!(b.used, 32);
        assert_eq!(readers.0, readers.1);
        drop(readers);
        assert_eq!(a.trim_cold(0), b.c29_trim(0));
        equal(&a, &b);
        assert_eq!(b.used, 0);
    }

    #[test]
    fn c29_cache_entry_cap_and_duplicate_before_eviction() {
        let mut a = Shard::default();
        let mut b = Shard::default();
        for i in 0..=MAX_ENTRIES as u64 {
            a.insert(k(i * 2), Arc::new(vec![42; 4]), MIB);
            b.c29_insert(k(i * 2), Arc::new(vec![42; 4]), MIB);
        }
        equal(&a, &b);
        assert_eq!(b.order.len(), MAX_ENTRIES);
        assert_eq!(b.order.front(), Some(&k(2)));
        b.c29_insert(k(2), Arc::new(vec![9; 6]), MIB);
        b.c29_insert(k(3), Arc::new(vec![8; 65]), 64);
        equal(&a, &b);
    }

    #[test]
    fn c29_cache_mixed_workload_matches_reference_at_every_step() {
        let mut a = Shard::default();
        let mut b = Shard::default();
        let mut v = 1u64;
        for _ in 0..4096 {
            v = v.wrapping_mul(6364136223846793005).wrapping_add(1);
            let key = k((v >> 32) % 31);
            let limit = (v as usize >> 12) % 784;
            match v & 7 {
                0 | 1 => assert_eq!(a.get(&key), b.get(&key)),
                2 => assert_eq!(a.trim_cold(limit), b.c29_trim(limit)),
                _ => {
                    let value = vec![v as u8; key.size as usize];
                    a.insert(key, Arc::new(value.clone()), limit);
                    b.c29_insert(key, Arc::new(value), limit);
                }
            }
            equal(&a, &b);
        }
    }
}

fn budget_mb(ram: Option<u64>) -> usize {
    match ram {
        Some(48..) => 768,
        Some(24..) => 512,
        Some(15..) => 192,
        _ => 0,
    }
}

// HNH M4. Runtime policy only. The existing explicit size always wins.
// Ceilings are per shard in bytes. No change to decoded bytes or I/O.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Limits {
    normal: usize,
    tight: usize,
    report: bool,
}

impl Limits {
    fn choose(ram: Option<u64>, manual: Option<usize>, mode: Option<&str>) -> Self {
        let base = manual.unwrap_or_else(|| budget_mb(ram)).min(2048);
        let (normal, tight) = match (mode, manual, ram) {
            (Some("eco"), None, Some(24..)) => (256, 192),
            (Some("eco"), None, Some(15..)) => (128, 96),
            _ => (base, base),
        };
        Self {
            normal: normal * MIB / SHARDS,
            tight: tight * MIB / SHARDS,
            report: matches!(mode, Some("eco" | "mesure")),
        }
    }

    fn current(self) -> usize {
        if self.normal == self.tight {
            return self.normal;
        }
        if CRITICAL.load(Relaxed) {
            return self.tight.min(if self.tight >= 192 * MIB / SHARDS { 96 } else { 64 } * MIB / SHARDS);
        }
        if TIGHT.load(Relaxed) { self.tight } else { self.normal }
    }
}

fn pressure(previous: bool, available_mb: Option<u64>) -> bool {
    match available_mb {
        Some(..=3072) => true,
        Some(4608..) => false,
        _ => previous,
    }
}

#[cfg(windows)]
pub(super) fn available_mb() -> Option<u64> {
    use windows_sys::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};
    let mut m = MEMORYSTATUSEX {
        dwLength: std::mem::size_of::<MEMORYSTATUSEX>() as u32,
        ..Default::default()
    };
    // SAFETY: Windows fills the live buffer of the declared size.
    (unsafe { GlobalMemoryStatusEx(&mut m) } != 0).then_some(m.ullAvailPhys >> 20)
}

#[cfg(not(windows))]
pub(super) fn available_mb() -> Option<u64> { None }

// Lower only the adaptive cache. Insertion already bypasses over-budget
// shards and trim_cold removes at most one unused entry per request.
static CRITICAL: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
fn critical(previous: bool, available: Option<u64>) -> bool {
    match available {
        Some(..=1536) => true,
        Some(2560..) => false,
        _ => previous,
    }
}
fn emergency() -> bool {
    static SWITCH: OnceLock<bool> = OnceLock::new();
    *SWITCH.get_or_init(|| std::env::var("LARP_HNH_RAM_URGENCE").as_deref() == Ok("1"))
}

static TIGHT: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
static HELD: AtomicU64 = AtomicU64::new(0);

fn limits() -> Limits {
    #[cfg(test)]
    if let Some(limit) = tests::LIMIT.get() {
        return Limits { normal: limit, tight: limit, report: false };
    }
    static LIMITS: OnceLock<Limits> = OnceLock::new();
    *LIMITS.get_or_init(|| {
        let cap = std::env::var("LARP_INFLATE_CACHE_MB").ok().and_then(|s| s.parse().ok());
        let mode = std::env::var("LARP_HNH_RAM_ZLIB").ok();
        let b = Limits::choose(super::total_ram_gib(), cap, mode.as_deref());
        if b.normal != b.tight {
            TIGHT.store(pressure(false, available_mb()), Relaxed);
        }
        let mb = b.current() * SHARDS / MIB;
        tracing::info!(mb, "dstorage: decoded zlib working set");
        b
    })
}

// Only called on measured cache operations, under that shard's lock.
fn track(before: usize, after: usize) {
    if after > before {
        HELD.fetch_add((after - before) as u64, Relaxed);
    } else if before > after {
        HELD.fetch_sub((before - after) as u64, Relaxed);
    }
}

fn sample(b: Limits, hit: bool) {
    static READS: AtomicU64 = AtomicU64::new(0);
    static HITS: AtomicU64 = AtomicU64::new(0);
    if hit {
        HITS.fetch_add(1, Relaxed);
    }
    let requests = READS.fetch_add(1, Relaxed) + 1;
    let guard = emergency() && b.normal != b.tight;
    let interval = if guard { 512 } else { 4096 };
    if requests % interval != 0 && requests != 1 {
        return;
    }
    // Outside all cache locks. Do not query memory on individual hits.
    let available = available_mb();
    let was = TIGHT.load(Relaxed);
    let tight = b.normal != b.tight && pressure(was, available);
    if tight != was {
        TIGHT.store(tight, Relaxed);
    }
    let old = CRITICAL.load(Relaxed);
    let next = guard && critical(old, available);
    if next != old {
        CRITICAL.store(next, Relaxed);
    }
    if tight != was || next != old || requests == 1 || requests % 16384 == 0 {
        tracing::info!(
            requests, hits = HITS.load(Relaxed),
            held_bytes = HELD.load(Relaxed), target_mib = b.current() * SHARDS / MIB,
            free_mib = ?available, "hnh zlib cache"
        );
    }
}

static CACHE: OnceLock<[Mutex<Shard>; SHARDS]> = OnceLock::new();

/// Give back disposable decoded blocks under resource pressure. In-flight
/// copies own their Arcs. Drop each shard outside its lock, before the next.
#[cold]
pub(super) fn release_decoded() {
    if let Some(shards) = CACHE.get() {
        // HNH M4: HELD only follows the shards while the report is on.
        let report = limits().report;
        for shard in shards {
            let mut guard = shard.lock().unwrap_or_else(|e| e.into_inner());
            let old = std::mem::take(&mut *guard);
            if report {
                track(old.used, 0);
            }
            drop(guard);
            drop(old);
        }
    }
}

fn shard(key: &Key) -> &'static Mutex<Shard> {
    let shards = CACHE.get_or_init(|| std::array::from_fn(|_| Mutex::default()));
    let seed = match key.source {
        Source::File {
            generation, offset, ..
        } => offset ^ generation.wrapping_mul(0x9e3779b97f4a7c15),
        Source::Memory(bytes) => u64::from_le_bytes(bytes[..8].try_into().unwrap()),
    };
    &shards[(seed.wrapping_mul(0x9e3779b97f4a7c15) >> 60) as usize]
}

fn count(hit: bool, size: usize, memory: bool) {
    static REPORT: OnceLock<bool> = OnceLock::new();
    if !*REPORT.get_or_init(|| std::env::var("LARP_INFLATE_STATS").as_deref() == Ok("1")) {
        return;
    }
    static REQUESTS: AtomicU64 = AtomicU64::new(0);
    static MEMORY: AtomicU64 = AtomicU64::new(0);
    static HITS: AtomicU64 = AtomicU64::new(0);
    static BYTES: AtomicU64 = AtomicU64::new(0);
    if hit {
        HITS.fetch_add(1, Relaxed);
        BYTES.fetch_add(size as u64, Relaxed);
    }
    if memory {
        MEMORY.fetch_add(1, Relaxed);
    }
    let requests = REQUESTS.fetch_add(1, Relaxed) + 1;
    if requests % 1024 == 0 {
        tracing::info!(
            requests,
            memory = MEMORY.load(Relaxed),
            hits = HITS.load(Relaxed),
            reused_mb = BYTES.load(Relaxed) >> 20,
            "dstorage: zlib reuse"
        );
    }
}

pub(super) enum Entry<'a> {
    Decoded(Arc<Vec<u8>>),
    Uncached(Scratch),
    Replay(SourceBytes<'a>),
}

impl Entry<'_> {
    pub(super) fn fill(self, request: &Request, out: &mut [u8]) -> Result<usize, HRESULT> {
        let bytes: &[u8] = match &self {
            Self::Decoded(bytes) => bytes,
            Self::Uncached(bytes) => bytes,
            Self::Replay(source) => {
                // A changed reread can succeed with a shorter stream. Replay
                // only on final failure, or the bad stream can taint the tail
                // of a successful request. Recovery copies only verified bytes.
                return recover(request, source, out).or_else(|why| {
                    super::inflate(source, out).map_err(|hr| {
                        super::fail_with_read(request, hr, &format!("zlib ({why})"), Some(source.len()))
                    })
                });
            }
        };
        out[..bytes.len()].copy_from_slice(bytes);
        Ok(bytes.len())
    }
}

/// File reads are stable for the life of the open, read-only, FILE_SHARE_READ
/// handle. A new open always receives a fresh generation, even at the same
/// path and object address. Memory sources can be overwritten between reads.
pub(super) fn serve(request: &Request) -> Option<Result<Entry<'_>, HRESULT>> {
    serve_with_limits(request, limits())
}

#[cfg(test)]
fn serve_with_limit(request: &Request, limit: usize) -> Option<Result<Entry<'_>, HRESULT>> {
    serve_with_limits(request, Limits { normal: limit, tight: limit, report: false })
}

fn serve_with_limits(request: &Request, b: Limits) -> Option<Result<Entry<'_>, HRESULT>> {
    let limit = b.current();
    if request.options != ZLIB && request.options != (ZLIB | MEMORY_SOURCE) {
        return None;
    }
    let size = request.destination_size;
    if size as usize > MAX_RECORD_BYTES || request.source_size == 0 || request.source.is_null() {
        return None;
    }
    if size < 4096 || size as usize > limit {
        // Keep retryable decodes private even with the cache disabled. A
        // decoder can write past its returned prefix (e.g. libdeflate's wide
        // stores on padded input). Never publish these bytes on success.
        return Some((|| {
            let compressed = super::unpacked_source(request, 0)?;
            let mut data = Scratch::intermediate(size as usize).map_err(|_| {
                super::fail(request, super::E_OUTOFMEMORY, "allocating zlib output")
            })?;
            let Ok(n) = super::inflate(&compressed, &mut data) else {
                return Ok(Entry::Replay(compressed));
            };
            data.truncate(n);
            Ok(Entry::Uncached(data))
        })());
    }
    let memory = request.options & MEMORY_SOURCE != 0;
    let source = if memory {
        // SAFETY: request validation and lifetime are the same as read_source.
        let bytes = unsafe {
            std::slice::from_raw_parts(request.source.cast::<u8>(), request.source_size as usize)
        };
        Source::Memory(*blake3::hash(bytes).as_bytes())
    } else {
        // SAFETY: file reference is held by this worker until completion.
        let file = unsafe { &*request.source.cast::<super::Instance<super::File>>() };
        Source::File {
            generation: file.state.generation,
            offset: request.offset,
            bytes: request.source_size,
        }
    };
    let key = Key { source, size };
    let bucket = shard(&key);
    let indexed = c29_cache();
    let (hit, shrinking, victim) = {
        let mut shard = bucket.lock().unwrap_or_else(|e| e.into_inner());
        let hit = shard.get(&key);
        let before = shard.used;
        let shrinking = b.normal != b.tight && before > limit;
        let victim = if !shrinking {
            None
        } else if indexed {
            shard.c29_trim(limit)
        } else {
            shard.trim_cold(limit)
        };
        if shrinking {
            track(before, shard.used);
        }
        (hit, shrinking, victim)
    };
    drop(victim);
    if b.report {
        sample(b, hit.is_some());
    }
    count(hit.is_some(), size as usize, memory);
    if let Some(data) = hit {
        return Some(Ok(Entry::Decoded(data)));
    }
    // No lock held during I/O, decoding or copying to the title. Cache only
    // successful results, and never remember uninitialised destination tails.
    Some((|| {
        // A cacheable plain zlib miss decodes directly into its own Vec.
        // Unlike the uncached path above, no intermediate Scratch is needed.
        let compressed = super::read_source_with_scratch(request, true)?;
        if c30_io::enabled() {
            return Ok(match c30_io::decode(bucket, key, b, shrinking, &compressed) {
                Ok(decoded) => Entry::Decoded(decoded),
                Err(_) => Entry::Replay(compressed),
            });
        }
        let recycle = !indexed && c29_io();
        let mut data = if recycle {
            c29_take(size as usize, shrinking || CRITICAL.load(Relaxed))
                .unwrap_or_else(|| vec![0; size as usize])
        } else {
            vec![0; size as usize]
        };
        // #820/#827: a decoder may have written part of a block when it
        // fails, with no reliable byte count. Keep the same source alive
        // through recovery and any final replay inside into_destination.
        let Ok(n) = super::inflate(&compressed, &mut data) else {
            return Ok(Entry::Replay(compressed));
        };
        data.truncate(n);

        let decoded = Arc::new(data);
        if !shrinking {
            // C32 is independent of the two older experiments. Do not retain
            // any victims across requests or defer frees at critical pressure.
            if !indexed && !recycle && c30_io::release_only() && !CRITICAL.load(Relaxed) {
                c30_io::admit_deferred(bucket, key, b, &decoded);
                return Ok(Entry::Decoded(decoded));
            }
            let mut spare = None;
            let mut shard = bucket.lock().unwrap_or_else(|e| e.into_inner());
            let before = shard.used;
            let current = b.current();
            // The target may have changed while decoding. Skip admission
            // rather than triggering an unbounded shrink in insert().
            if b.normal == b.tight || before <= current {
                if indexed {
                    shard.c29_insert(key, decoded.clone(), current);
                } else if recycle {
                    // Bound the deferred release to one small allocation.
                    shard.insert_with(key, decoded.clone(), current, |old| {
                        if spare.is_none() && old.capacity() <= C29_MAX && old.len() == old.capacity() {
                            spare = Some(old);
                        }
                    });
                } else {
                    shard.insert(key, decoded.clone(), current);
                }
                if b.report {
                    track(before, shard.used);
                }
            }
            drop(shard);
            if let Some(old) = spare {
                c29_offer(old, CRITICAL.load(Relaxed));
            }
        }
        Ok(Entry::Decoded(decoded))
    })())
}

/// Failed plain file reads only. Use the original handle for the retry,
/// independently of the decoded cache. Never extend a borrowed memory span.
#[cold]
pub(super) fn recover(request: &Request, source: &[u8], out: &mut [u8]) -> Result<usize, &'static str> {
    if request.options != ZLIB {
        return Err("no archive retry for a memory source");
    }
    let file = request.file_source().ok_or("no file for archive retry")?;
    // SAFETY: queued file requests keep the original file alive until completion.
    let entry = unsafe { &(*file).state };
    retry_archive(
        source,
        out,
        entry.id.as_ref().and_then(super::store::FileId::basename),
        request.offset,
        entry.length.or_else(|| entry.file.metadata().ok().map(|m| m.len())),
        |buf, at| super::read_exact_at(&entry.file, buf, at),
    )
}

// A trailer read or size check can fail after the first decode error.
// Only a terminal decoder error can diagnose the record's contents.
#[derive(Debug, PartialEq, Eq)]
enum RetryError {
    Decode(&'static str),
    Other(&'static str),
}

impl From<&'static str> for RetryError {
    fn from(why: &'static str) -> Self {
        Self::Other(why)
    }
}

impl RetryError {
    fn reason(&self) -> &'static str {
        match *self {
            Self::Decode(why) | Self::Other(why) => why,
        }
    }
}

fn finish_record(source: &mut Vec<u8>, out: &mut [u8], tail: &[u8]) -> Result<usize, RetryError> {
    let tail = &tail[..tail.len().min(4)];
    if source.len() > MAX_RECORD_BYTES - tail.len() {
        return Err(RetryError::Other("record size outside archive retry limits"));
    }
    // A normal Vec growth here can double the buffer for just four bytes.
    source.try_reserve_exact(tail.len()).map_err(|_| "no memory for retry")?;
    source.extend_from_slice(tail);
    let n = super::inflate_zlib(source, out).map_err(RetryError::Decode)?;
    if n != out.len() {
        return Err(RetryError::Other("completed record did not fill destination"));
    }
    Ok(n)
}

// #820: distinguish transient reads from a reproducibly invalid stream.
// Bypass the pool of reopened handles. Only a complete, checksum-verified
// zlib stream can turn a failed request into a successful one.
#[cold]
fn retry_archive(
    source: &[u8],
    output: &mut [u8],
    archive: Option<&str>,
    offset: u64,
    length: Option<u64>,
    mut read: impl FnMut(&mut [u8], u64) -> Result<(), (usize, HRESULT)>,
) -> Result<usize, &'static str> {
    // Uncached requests can have much larger destinations. Bound both
    // scratch buffers before rereading, even for a tiny compressed record.
    if source.is_empty() || source.len() > MAX_RECORD_BYTES || output.len() > MAX_RECORD_BYTES {
        return Err("record size outside archive retry limits");
    }
    let mut fresh = vec![0; source.len()];
    // An I/O error can itself be ERROR_INVALID_DATA. Never interpret it as
    // a decoder failure or try adding a trailer to a partially read buffer.
    let mut read_part = |buf: &mut [u8], at, part| {
        read(buf, at).map_err(|(done, hr)| {
            tracing::warn!(
                archive, offset, part, at, requested = buf.len(), read = done,
                retry_hr = format_args!("{:#010x}", hr as u32),
                "dstorage: archive retry read failed"
            );
            "archive retry read failed"
        })
    };
    read_part(&mut fresh, offset, "record")?;
    let read_len = fresh.len();
    let digest = blake3::hash(&fresh);
    let changed = source != fresh;
    // Leave the first decoder's partial writes intact if either retry fails.
    let mut decoded = Vec::new();
    decoded.try_reserve_exact(output.len()).map_err(|_| "no memory for retry")?;
    decoded.resize(output.len(), 0);
    let mut trailer_read = 0;
    let result = super::inflate_zlib(&fresh, &mut decoded).or_else(|why| {
        // #827: some 64 KiB RPF records omit the end of the four-byte
        // Adler-32 trailer from source_size. Never read beyond EOF.
        if output.len() != 65536 || !archive.is_some_and(|name| name.ends_with(".rpf")) {
            return Err(RetryError::Decode(why));
        }
        let at = offset.checked_add(source.len() as u64).ok_or("record offset overflow")?;
        let available = length.ok_or("archive length unknown")?.saturating_sub(at);
        let tail = available.min(4) as usize;
        if tail == 0 {
            return Err(RetryError::Decode(why));
        }
        let mut extra = [0; 4];
        read_part(&mut extra[..tail], at, "trailer")?;
        trailer_read = tail;
        finish_record(&mut fresh, &mut decoded, &extra[..tail])
    });
    tracing::warn!(
        archive, offset, requested = source.len(), read = read_len, trailer_read,
        digest = %digest, changed, written = result.as_ref().ok().copied(),
        recovered = result.is_ok(), reason = result.as_ref().err().map(RetryError::reason),
        "dstorage: retried archive read with zlib-rs"
    );
    let n = result.map_err(|error| match error {
        RetryError::Decode(_) if !changed && source.iter().all(|&byte| byte == 0) => {
            "archive record was all zeros on both reads"
        }
        _ => error.reason(),
    })?;
    output[..n].copy_from_slice(&decoded[..n]);
    Ok(n)
}

#[cfg(test)]
pub(super) mod tests {
    use super::super::{
        Destination, FILE_VTABLE, File, INVALID_DATA, Instance, Object, execute, store,
    };
    use super::*;
    use std::cell::Cell;

    thread_local! {
        pub(in super::super) static NOTIFIED: Cell<Option<(usize, usize)>> = const { Cell::new(None) };
        pub(super) static LIMIT: Cell<Option<usize>> = const { Cell::new(None) };
    }

    pub(super) fn compressed(len: usize) -> Vec<u8> {
        let mut output = vec![0; zlib_rs::compress_bound(len)];
        let (stream, code) =
            zlib_rs::compress_slice(&mut output, &vec![0x33; len], Default::default());
        assert_eq!(code, zlib_rs::ReturnCode::Ok);
        stream.to_vec()
    }

    // Compare the actual request dispatcher with the cache disabled, on a
    // miss, and on a second request. Observe the post-fill GPU notification
    // on this worker, including when the decoder reports an error.
    fn compare(
        request: Request,
        key: Key,
        expected: Result<(), HRESULT>,
        cacheable: bool,
    ) -> Vec<u8> {
        let mut baseline = Vec::new();
        let size = request.destination_size as usize;
        for limit in [0, MIB, MIB] {
            let mut out = vec![0xa5; size];
            let request = Request {
                destination: out.as_mut_ptr().cast(),
                ..request
            };
            NOTIFIED.set(None);
            LIMIT.set(Some(limit));
            let result = execute(&request, Some(&Destination::Title)).map(drop);
            LIMIT.set(None);
            assert_eq!(result, expected, "{key:?} limit={limit}");
            assert_eq!(NOTIFIED.take(), Some((request.destination as usize, size)));
            if limit == 0 {
                baseline = out;
            } else {
                assert!(out == baseline, "cached output differed from direct output");
                assert_eq!(
                    shard(&key).lock().unwrap().data.contains_key(&key),
                    cacheable
                );
            }
        }
        baseline
    }

    pub(super) fn memory_request(source: &[u8], size: usize) -> (Request, Key) {
        let request = Request {
            options: ZLIB | MEMORY_SOURCE,
            source: source.as_ptr().cast(),
            offset: 0,
            source_size: source.len() as u32,
            destination_size: size as u32,
            intermediate_size: 0,
            destination: std::ptr::null_mut(),
            _page_offset: 0,
            tag: 0,
            name: std::ptr::null(),
        };
        let key = Key {
            source: Source::Memory(*blake3::hash(source).as_bytes()),
            size: size as u32,
        };
        (request, key)
    }

    fn archive(
        source: &[u8],
        missing: usize,
        size: usize,
        expected: Result<(), HRESULT>,
    ) -> Vec<u8> {
        archive_with_first_read(source, missing, size, expected, None)
    }

    fn archive_with_first_read(
        source: &[u8],
        missing: usize,
        size: usize,
        expected: Result<(), HRESULT>,
        first_read: Option<&[u8]>,
    ) -> Vec<u8> {
        static NEXT: AtomicU64 = AtomicU64::new(0);
        let id = NEXT.fetch_add(1, Relaxed);
        let path = std::env::temp_dir().join(format!("larp-zlib-{}-{id}.rpf", std::process::id()));
        std::fs::write(&path, source).unwrap();
        let handle = std::fs::File::open(&path).unwrap();
        let id = store::FileId::of(path.to_str().unwrap(), &handle);
        let file = Instance {
            base: Object::new("dstorage file", &FILE_VTABLE),
            refs: std::sync::atomic::AtomicU32::new(1),
            state: File::new(handle, id),
        };
        // Feed the pooled reader a different record. Recovery always uses
        // the original handle, so no file needs to change while open.
        let alternate = path.with_extension("first");
        if let Some(bytes) = first_read {
            assert_eq!(bytes.len(), source.len());
            std::fs::write(&alternate, bytes).unwrap();
            let reader = std::fs::File::open(&alternate).unwrap();
            file.state.readers.lock().unwrap().push(reader);
        }
        let (mut request, mut key) = memory_request(source, size);
        request.source = std::ptr::from_ref(&file).cast();
        request.options = ZLIB;
        request.source_size -= missing as u32;
        key.source = Source::File {
            generation: file.state.generation,
            offset: 0,
            bytes: request.source_size,
        };
        let cacheable = expected.is_ok() && missing == 0 && first_read.is_none();
        let out = compare(request, key, expected, cacheable);
        drop(file);
        if first_read.is_some() {
            std::fs::remove_file(alternate).unwrap();
        }
        std::fs::remove_file(path).unwrap();
        out
    }

    #[test]
    fn shorter_verified_reread_cannot_publish_the_failed_decoders_tail() {
        let mut bad = compressed(8192);
        *bad.last_mut().unwrap() ^= 1;
        let mut good = compressed(4096);
        assert!(good.len() <= bad.len());
        good.resize(bad.len(), 0);

        // Prove the original decoder writes past the end of the good stream.
        let mut partial = vec![0xa5; 8192];
        assert_eq!(super::super::inflate(&bad, &mut partial), Err(INVALID_DATA));
        assert_eq!(partial[4096], 0x33);
        Scratch::intermediate(8192).unwrap().fill(0xcc);
        let out = archive_with_first_read(&good, 0, 8192, Ok(()), Some(&bad));
        assert_eq!(&out[..4096], &[0x33; 4096]);
        assert_eq!(&out[4096..], &[0xa5; 4096]);
    }

    #[test]
    fn padded_short_stream_publishes_only_the_returned_prefix() {
        // A fixed-Huffman 'A' followed by enough input padding to exercise
        // libdeflate's fast loop, which stores two bytes for one literal.
        let mut stream = vec![0x78, 0x9c, 0x73, 0x04, 0, 0, 0x42, 0, 0x42];
        stream.extend_from_slice(&[0; 64]);
        let (request, key) = memory_request(&stream, 4096);
        let out = compare(request, key, Ok(()), true);
        assert_eq!(out[0], b'A');
        assert!(out[1..].iter().all(|&byte| byte == 0xa5));
    }

    #[test]
    fn zlib_before_bcpack_exposes_only_the_inflated_bytes_on_reuse() {
        let mut retained = super::super::Scratch::intermediate(16384).unwrap();
        retained.fill(0xa5);
        let at = retained.as_ptr();
        drop(retained);
        let compressed = compressed(4096);
        let (mut request, _) = memory_request(&compressed, 8192);
        request.options |= 1 << 1;
        request.intermediate_size = 8192;
        let packed = super::super::unpacked_source(&request, 1).unwrap();
        assert_eq!(packed.as_ptr(), at);
        assert_eq!(&*packed, &[0x33; 4096]);
    }

    #[test]
    fn damaged_streams_preserve_partial_writes_error_and_untouched_tail() {
        for (size, payload) in [(65536, 65536), (393216, 393216), (393216, 393216 - 4096)] {
            let mut source = compressed(payload);
            *source.last_mut().unwrap() ^= 1;
            let out = archive(&source, 0, size, Err(INVALID_DATA));
            assert!(out[..payload].iter().all(|&b| b == 0x33));
            assert!(out[payload..].iter().rev().take(64).all(|&b| b == 0xa5));
            let (request, key) = memory_request(&source, size);
            let out = compare(request, key, Err(INVALID_DATA), false);
            assert!(out[..payload].iter().all(|&b| b == 0x33));
        }
        let (request, key) = memory_request(b"not a zlib stream", 65536);
        assert!(
            compare(request, key, Err(INVALID_DATA), false)
                .iter()
                .all(|&b| b == 0xa5)
        );
    }

    #[test]
    fn complete_short_and_truncated_records_use_the_same_destination_contract() {
        let full = compressed(65536);
        for missing in 0..=4 {
            let out = archive(&full, missing, 65536, Ok(()));
            assert!(out.iter().all(|&b| b == 0x33));
        }
        archive(&full, 5, 65536, Err(INVALID_DATA));
        archive(&full, 1, 131072, Err(INVALID_DATA));
        let (request, key) = memory_request(&full[..full.len() - 1], 65536);
        compare(request, key, Err(INVALID_DATA), false);
        // Uncacheable output sizes must continue through the ordinary path.
        let (request, key) = memory_request(&full, 4 * MIB + 1);
        let out = compare(request, key, Ok(()), false);
        assert_eq!(out[65536], 0xa5);
        let short = compressed(61440);
        let out = archive(&short, 0, 65536, Ok(()));
        assert!(out[..61440].iter().all(|&b| b == 0x33));
        assert!(out[61440..].iter().all(|&b| b == 0xa5));
    }

    fn key(i: u64) -> Key {
        Key {
            source: Source::File {
                generation: i,
                offset: 0,
                bytes: 4,
            },
            size: 8,
        }
    }

    #[test]
    fn c29_io_evict_preserves_order_budget_and_active_readers() {
        let _ = C29_SPARE.with(|s| s.take());
        let (mut reference, mut variant) = (Shard::default(), Shard::default());
        for i in [1, 2, 1, 3, 4, 5, 6, 7] {
            let mut candidate = None;
            reference.insert(key(i), Arc::new(vec![i as u8; 8192]), 16384);
            variant.insert_with(key(i), Arc::new(vec![i as u8; 8192]), 16384, |v| candidate = Some(v));
            assert_eq!(reference.used, variant.used);
            assert_eq!(reference.order, variant.order);
            assert_eq!(reference.data, variant.data);
            if let Some(old) = candidate {
                let reader = old.clone();
                c29_offer(old, false);
                assert!(c29_take(8192, false).is_none());
                assert_eq!(reader.len(), 8192);
            }
            assert_eq!(reference.get(&key(1)), variant.get(&key(1)));
        }
    }

    #[test]
    fn c29_io_exact_size_cap_and_pressure() {
        let _ = C29_SPARE.with(|s| s.take());
        c29_offer(Arc::new(vec![1; C29_MAX + 1]), false);
        assert!(c29_take(C29_MAX + 1, false).is_none());
        c29_offer(Arc::new(vec![1; C29_MAX]), true);
        assert!(c29_take(C29_MAX, false).is_none());
        c29_offer(Arc::new(vec![1; C29_MAX]), false);
        assert!(c29_take(C29_MAX, true).is_none());
        assert!(c29_take(C29_MAX, false).is_none());
        c29_offer(Arc::new(vec![2; 8192]), false);
        assert!(c29_take(4096, false).is_none());
        let mut short = vec![2; 8192];
        short.truncate(4096);
        c29_offer(Arc::new(short), false);
        assert!(c29_take(4096, false).is_none());
        c29_offer(Arc::new(vec![2; 8192]), false);
        std::thread::spawn(|| assert!(c29_take(8192, false).is_none())).join().unwrap();
        assert_eq!(c29_take(8192, false).unwrap().len(), 8192);
    }

    #[test]
    fn c29_io_success_only_exposes_verified_prefix() {
        let src = compressed(4096);
        let (req, _) = memory_request(&src, 8192);
        let old = Arc::new(vec![0x77; 8192]);
        let at = old.as_ptr();
        c29_offer(old, false);
        let mut recycled = c29_take(8192, false).unwrap();
        assert_eq!(recycled.as_ptr(), at);
        let n = super::super::inflate(&src, &mut recycled).unwrap();
        recycled.truncate(n);
        let mut dst = vec![0xa5; 8192];
        assert_eq!(Entry::Decoded(Arc::new(recycled)).fill(&req, &mut dst), Ok(4096));
        assert!(dst[..4096].iter().all(|&x| x == 0x33));
        assert!(dst[4096..].iter().all(|&x| x == 0xa5));
        assert!(c29_take(8192, false).is_none());
    }

    #[test]
    fn c29_io_failed_decode_never_returns_to_recycling_slot() {
        let mut bad = compressed(8192);
        *bad.last_mut().unwrap() ^= 1;
        c29_offer(Arc::new(vec![0x81; 8192]), false);
        let mut private = c29_take(8192, false).unwrap();
        assert!(super::super::inflate(&bad, &mut private).is_err());
        drop(private);
        assert!(c29_take(8192, false).is_none());
    }
    #[test]
    fn hnh_cache_limits_honour_user_choices_and_hysteresis() {
        let cap = |ram, manual, mode| {
            let b = Limits::choose(ram, manual, mode);
            (b.normal * SHARDS / MIB, b.tight * SHARDS / MIB, b.report)
        };
        assert_eq!(cap(Some(31), None, None), (512, 512, false));
        assert_eq!(cap(Some(31), None, Some("mesure")), (512, 512, true));
        assert_eq!(cap(Some(31), None, Some("eco")), (256, 192, true));
        assert_eq!(cap(Some(15), None, Some("eco")), (128, 96, true));
        assert_eq!(cap(Some(12), None, Some("eco")), (0, 0, true));
        assert_eq!(cap(None, None, Some("eco")), (0, 0, true));
        assert_eq!(cap(Some(31), Some(0), Some("eco")), (0, 0, true));
        assert_eq!(cap(Some(31), Some(320), Some("eco")), (320, 320, true));
        assert!(pressure(false, Some(3072)));
        assert!(pressure(true, Some(3900)));
        assert!(!pressure(false, Some(3900)));
        assert!(!pressure(true, Some(4608)));
        assert!(pressure(true, None));
    }

    #[test]
    fn hnh_cold_aging_is_bounded_and_respects_readers() {
        let mut cache = Shard::default();
        for i in 0..4 {
            cache.insert(key(i), Arc::new(vec![i as u8; 8]), 32);
        }
        let active = cache.get(&key(0)).unwrap();
        drop(cache.get(&key(1)));
        assert!(cache.trim_cold(16).is_none());
        assert_eq!(cache.used, 32);
        assert_eq!(cache.trim_cold(16).unwrap().as_slice(), &[2; 8]);
        assert_eq!(cache.used, 24);
        assert_eq!(cache.trim_cold(16).unwrap().as_slice(), &[3; 8]);
        assert!(cache.trim_cold(16).is_none());
        assert_eq!(cache.trim_cold(0).unwrap().as_slice(), &[1; 8]);
        assert_eq!(cache.used, 8);
        assert!(cache.trim_cold(0).is_none());
        assert_eq!(active.as_slice(), &[0; 8]);
        drop(active);
        assert!(cache.trim_cold(0).is_some());
        assert_eq!((cache.used, cache.order.len(), cache.data.len()), (0, 0, 0));
    }

    #[test]
    fn pressure_releases_cache_ownership_but_keeps_active_copies() {
        // Clearing the process-wide cache must not race the cache hit tests.
        const CHILD: &str = "LARP_TEST_DSTORAGE_PRESSURE";
        if std::env::var_os(CHILD).is_none() {
            let output = std::process::Command::new(std::env::current_exe().unwrap())
                .args(["--exact", std::thread::current().name().unwrap(), "--nocapture"])
                .env(CHILD, "1")
                .output()
                .unwrap();
            let stdout = String::from_utf8_lossy(&output.stdout);
            assert!(
                output.status.success() && stdout.contains("1 passed;"),
                "{stdout}{}",
                String::from_utf8_lossy(&output.stderr)
            );
            return;
        }

        let bucket = shard(&key(0));
        let mut cache = bucket.lock().unwrap();
        cache.insert(key(0), Arc::new(vec![7; 8]), 16);
        cache.insert(key(1), Arc::new(vec![9; 8]), 16);
        let active = cache.get(&key(0)).unwrap();
        let idle = Arc::downgrade(&cache.get(&key(1)).unwrap());
        drop(cache);

        release_decoded();
        assert!(idle.upgrade().is_none());
        assert_eq!(Arc::strong_count(&active), 1);
        assert_eq!(active.as_slice(), &[7; 8]);
        let mut cache = bucket.lock().unwrap();
        assert_eq!((cache.used, cache.order.len(), cache.data.len()), (0, 0, 0));
        cache.insert(key(0), Arc::new(vec![3; 8]), 8);
        assert_eq!(cache.get(&key(0)).unwrap().as_slice(), &[3; 8]);
    }

    #[test]
    fn clock_keeps_hot_entries_and_active_copies_survive_eviction() {
        let mut cache = Shard::default();
        for i in 0..2 {
            cache.insert(key(i), Arc::new(vec![i as u8; 8]), 16);
        }
        let hold = cache.get(&key(0)).unwrap();
        cache.insert(key(2), Arc::new(vec![2; 8]), 16);
        assert!(cache.get(&key(1)).is_none());
        assert!(cache.get(&key(0)).is_some());
        for i in 3..9 {
            cache.insert(key(i), Arc::new(vec![i as u8; 8]), 16);
        }
        assert_eq!(hold.as_slice(), &[0; 8]);
        assert_eq!(cache.used, 16);
    }
    #[test]
    fn concurrent_misses_cannot_double_charge_or_override_a_value() {
        let mut cache = Shard::default();
        for _ in 0..4 {
            cache.insert(key(1), Arc::new(vec![3; 8]), 8);
        }
        assert_eq!((cache.used, cache.order.len()), (8, 1));
        assert!(cache.get(&key(2)).is_none());
        assert!(cache.get(&Key { size: 7, ..key(1) }).is_none());
        cache.insert(key(3), Arc::new(vec![0; 9]), 8);
        assert!(cache.get(&key(1)).is_some());
        assert_eq!(budget_mb(Some(8)), 0);
    }

    #[test]
    fn short_archive_trailer_requires_checksum_and_exact_length() {
        // zlib-compressed 4096 x 'A'.
        let data = [
            120, 156, 237, 193, 1, 13, 0, 0, 0, 194, 160, 108, 239, 95, 202, 30, 14, 40, 0, 0, 0,
            160, 115, 3, 255, 173, 16, 61,
        ];
        for missing in 1..=5 {
            let (head, tail) = data.split_at(data.len() - missing);
            let mut out = vec![0; 4096];
            let result = finish_record(&mut head.to_vec(), &mut out, tail);
            if missing == 5 {
                assert!(result.is_err());
            } else {
                assert_eq!(result.unwrap(), 4096);
                assert!(out.iter().all(|&b| b == b'A'));
            }
            assert!(finish_record(&mut head.to_vec(), &mut out, &[0; 4]).is_err());
            assert!(finish_record(&mut head.to_vec(), &mut [0; 4097], tail).is_err());
        }
    }

    #[test]
    fn oversized_retry_is_skipped_before_rereading_or_writing() {
        let mut oversized = vec![0xa5; MAX_RECORD_BYTES + 1];
        let mut small = [0x33; 16];
        assert_eq!(
            retry_archive(&small, &mut oversized, None, 0, None, |_, _| panic!("unexpected reread")),
            Err("record size outside archive retry limits")
        );
        assert_eq!(
            retry_archive(&oversized, &mut small, None, 0, None, |_, _| panic!("unexpected reread")),
            Err("record size outside archive retry limits")
        );
        assert!(oversized.iter().all(|&b| b == 0xa5));
        assert_eq!(small, [0x33; 16]);

        oversized.truncate(MAX_RECORD_BYTES);
        assert_eq!(
            finish_record(&mut oversized, &mut small, &[0; 4]),
            Err(RetryError::Other("record size outside archive retry limits"))
        );
        assert_eq!(oversized.len(), MAX_RECORD_BYTES);
    }

    #[test]
    fn file_retry_requires_a_complete_valid_stream() {
        let good = [
            120, 156, 237, 193, 1, 13, 0, 0, 0, 194, 160, 108, 239, 95, 202, 30, 14, 40, 0, 0, 0,
            160, 115, 3, 255, 173, 16, 61,
        ];
        let mut bad = good;
        bad[27] ^= 1;
        let mut output = vec![0; 8192];
        assert!(super::super::inflate(&bad, &mut output).is_err());
        let retry = retry_archive(&bad, &mut output, None, 123, None, |buf, _| {
            buf.copy_from_slice(&bad);
            Ok(())
        });
        assert_eq!(retry, Err("incorrect data check"));
        output.fill(0xa5);
        let n = retry_archive(&bad, &mut output, Some("test.rpf"), 123, None, |buf, _| {
            buf.copy_from_slice(&good);
            Ok(())
        })
        .unwrap();
        assert_eq!(n, 4096);
        assert_eq!(&output[..n], &[0x41; 4096]);
        assert!(output[n..].iter().all(|&b| b == 0xa5));
    }

    #[test]
    fn zero_record_diagnosis_requires_two_complete_identical_reads() {
        let zeros = [0; 32];
        let mut damaged = zeros;
        damaged[31] = 1;
        let mut out = [0xa5; 4096];
        let raw = |bytes: &[u8]| super::super::inflate_zlib(bytes, &mut [0; 4096]).unwrap_err();
        for (first, second, expected) in [
            (zeros, zeros, "archive record was all zeros on both reads"),
            (damaged, zeros, raw(&zeros)),
            (zeros, damaged, raw(&damaged)),
            (damaged, damaged, raw(&damaged)),
        ] {
            let result = retry_archive(&first, &mut out, None, 0, None, |buf, _| {
                buf.copy_from_slice(&second);
                Ok(())
            });
            assert_eq!(result, Err(expected));
            assert_eq!(out, [0xa5; 4096]);
        }
        assert_eq!(
            retry_archive(&[], &mut out, None, 0, None, |_, _| panic!("unexpected reread")),
            Err("record size outside archive retry limits")
        );
        assert_eq!(
            retry_archive(&zeros, &mut out, None, 0, None, |_, _| Err((8, INVALID_DATA))),
            Err("archive retry read failed")
        );
        // Exercise the dispatcher with caching disabled and enabled.
        archive(&zeros, 0, 4096, Err(INVALID_DATA));
    }

    #[test]
    fn zero_record_diagnosis_excludes_trailer_bytes_and_preserves_io_errors() {
        let mut out = vec![0xa5; 65536];
        for fail_trailer in [false, true] {
            let read = |buf: &mut [u8], at| {
                if at == 0 {
                    buf.fill(0);
                } else {
                    assert_eq!(at, 32);
                    if fail_trailer {
                        return Err((0, INVALID_DATA));
                    }
                    buf.fill(1);
                }
                Ok(())
            };
            let result = retry_archive(&[0; 32], &mut out, Some("test.rpf"), 0, Some(36), read);
            let why = if fail_trailer {
                "archive retry read failed"
            } else {
                "archive record was all zeros on both reads"
            };
            assert_eq!(result, Err(why));
            assert!(out.iter().all(|&b| b == 0xa5));
        }
    }

    #[test]
    fn failed_reread_never_uses_a_partial_record_or_replaces_the_first_writes() {
        let mut record = compressed(65536);
        let mut out = vec![0xa5; 65536];
        let mut calls = 0;
        let result = retry_archive(&record, &mut out, Some("test.rpf"), 123, Some(4096), |buf, at| {
            calls += 1;
            assert_eq!(at, 123);
            buf[..8].copy_from_slice(&record[..8]);
            Err((8, INVALID_DATA))
        });
        assert_eq!(result, Err("archive retry read failed"));
        assert_eq!(calls, 1);
        assert!(out.iter().all(|&b| b == 0xa5));

        // A different, damaged reread can itself produce all 64 KiB before
        // failing its checksum. None of those writes should escape.
        *record.last_mut().unwrap() ^= 1;
        let result = retry_archive(
            &vec![0; record.len()],
            &mut out,
            Some("test.rpf"),
            123,
            Some(4096),
            |buf, at| {
                if at == 123 {
                    buf.copy_from_slice(&record);
                } else {
                    assert_eq!(at, 123 + record.len() as u64);
                    buf.fill(0);
                }
                Ok(())
            },
        );
        assert!(result.is_err());
        assert!(out.iter().all(|&b| b == 0xa5));
    }

    #[test]
    fn repeated_decode_matches_bytes_and_never_reuses_a_mutated_memory_source() {
        // Two equal-size compressed streams at the same address, shorter than
        // the destination. A cache hit must not change either written length.
        let mut src: [u8; 28] = [
            120, 156, 237, 193, 1, 13, 0, 0, 0, 194, 160, 108, 239, 95, 202, 30, 14, 40, 0, 0, 0,
            160, 115, 3, 255, 173, 16, 61,
        ];
        let mut req = Request {
            options: ZLIB | MEMORY_SOURCE,
            source: src.as_ptr().cast(),
            offset: 0,
            source_size: src.len() as u32,
            destination_size: 8192,
            intermediate_size: 0,
            destination: std::ptr::null_mut(),
            _page_offset: 0,
            tag: 0,
            name: std::ptr::null(),
        };
        assert!(matches!(serve_with_limit(&req, 0), Some(Ok(Entry::Uncached(_)))));
        let decoded = |r: &Request| match serve_with_limit(r, MIB).unwrap().unwrap() {
            Entry::Decoded(bytes) => bytes,
            Entry::Uncached(_) => panic!("cacheable stream unexpectedly bypassed the cache"),
            Entry::Replay(_) => panic!("valid stream unexpectedly failed"),
        };
        let first = decoded(&req);
        let again = decoded(&req);
        assert!(Arc::ptr_eq(&first, &again));
        assert_eq!(first.as_slice(), &[0x41; 4096]);
        src.copy_from_slice(&[
            120, 156, 237, 193, 1, 13, 0, 0, 0, 194, 160, 110, 239, 31, 202, 30, 14, 40, 0, 0, 0,
            160, 115, 3, 15, 60, 32, 61,
        ]);
        req.source = src.as_ptr().cast();
        let changed = decoded(&req);
        assert_eq!(changed.as_slice(), &[0x42; 4096]);
        req.options |= super::super::BCPACK;
        assert!(serve_with_limit(&req, MIB).is_none());
    }

    #[test]
    fn source_ranges_and_output_limits_distinguish_entries() {
        let original = key(1);
        let mut other = original;
        if let Source::File { ref mut offset, .. } = other.source {
            *offset = 65536;
        }
        assert_ne!(original, other);
        if let Source::File {
            ref mut offset,
            ref mut bytes,
            ..
        } = other.source
        {
            *offset = 0;
            *bytes += 1;
        }
        assert_ne!(original, other);
        assert_ne!(original, key(2));
    }
}
