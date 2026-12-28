//! The page tracker (HNH build, chantier 1, K3; not in VODKA 0.7.1).
//!
//! For each big title buffer VODKA keeps in two sides (`shadow::Card`, 1 MiB
//! and more), it records, by pages of 64 KiB, which pages the CPU wrote and
//! which pages shaders were declared to write (`Shadow::gpu_writes`: the
//! unordered-access views and the copy destinations the lists declare).
//! That gives each buffer a class:
//!
//! - [`Class::NeverShader`]: the CPU wrote, no shader ever wrote a page of
//!   it. Its card side can be the only copy (the idea of Kelvaroq's page
//!   tracker: one home for what only the CPU writes);
//! - [`Class::ShaderOnly`]: only shaders wrote it;
//! - [`Class::Mixed`]: both;
//! - [`Class::Untouched`]: neither yet.
//!
//! It also counts the dirty pages the CPU wrote between two submissions,
//! and writes one INFO line every 5 s with the counts that size M1's gain
//! (the bytes of buffers, and of pages, no shader ever wrote).
//!
//! Switch `LARP_HNH_TRACEUR=1`, off by default: every entry point then
//! returns after one atomic load and nothing is kept. The tracker only
//! reads what the shadow layer already knows; it changes no copy.
//!
//! API for the one-copy work (`chantier1/une-copie`): [`never_shader`],
//! [`page_shader_written`], [`class`], [`take_dirty_pages`].

use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Mutex, OnceLock};

/// A page, in bytes.
pub(crate) const PAGE: usize = 64 * 1024;

/// What writes a big buffer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Class {
    Untouched,
    NeverShader,
    ShaderOnly,
    Mixed,
}

/// `LARP_HNH_TRACEUR=1` (also `true`, `on`, `yes`).
pub(crate) fn enabled() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| {
        let on = std::env::var("LARP_HNH_TRACEUR")
            .ok()
            .is_some_and(|v| matches!(v.trim().to_ascii_lowercase().as_str(), "1" | "on" | "true" | "yes"));
        if on {
            tracing::info!("the page tracker is on (LARP_HNH_TRACEUR=1): CPU and shader writes of big buffers, by 64 KiB pages");
        }
        on
    })
}

fn bit_set(bits: &mut [u64], page: usize) -> bool {
    let (w, b) = (page / 64, page % 64);
    let was = bits[w] >> b & 1 != 0;
    bits[w] |= 1 << b;
    !was
}

fn bit_get(bits: &[u64], page: usize) -> bool {
    bits.get(page / 64).is_some_and(|w| w >> (page % 64) & 1 != 0)
}

fn ones(bits: &[u64]) -> u64 {
    bits.iter().map(|w| u64::from(w.count_ones())).sum()
}

/// One buffer's pages.
#[derive(Default)]
struct Track {
    pages: usize,
    /// Pages the CPU wrote, ever; and since the last sweep.
    cpu: Vec<u64>,
    fresh: Vec<u64>,
    /// Pages shaders were declared to write, ever.
    gpu: Vec<u64>,
}

impl Track {
    fn new(size: usize) -> Track {
        let pages = size.div_ceil(PAGE).max(1);
        let words = pages.div_ceil(64);
        Track { pages, cpu: vec![0; words], fresh: vec![0; words], gpu: vec![0; words] }
    }

    fn range(&self, from: usize, to: usize) -> std::ops::Range<usize> {
        let first = from / PAGE;
        let last = to.div_ceil(PAGE).min(self.pages);
        first.min(last)..last
    }

    fn class(&self) -> Class {
        match (ones(&self.cpu) != 0, ones(&self.gpu) != 0) {
            (false, false) => Class::Untouched,
            (_, false) => Class::NeverShader,
            (false, true) => Class::ShaderOnly,
            (true, true) => Class::Mixed,
        }
    }
}

/// What a 5 s line says, and what the tests read.
#[derive(Default, Debug, PartialEq, Eq)]
pub(crate) struct Summary {
    pub(crate) buffers: [u64; 4],
    /// Bytes of the buffers, by class (same order as `buffers`).
    pub(crate) bytes: [u64; 4],
    /// Pages the CPU wrote that no shader ever wrote a page of... in the
    /// buffers where shaders write elsewhere (the pages a one-copy scheme
    /// per page could also lose).
    pub(crate) cpu_pages_never_shader: u64,
    pub(crate) cpu_pages: u64,
    pub(crate) shader_pages: u64,
}

fn index(class: Class) -> usize {
    class as usize
}

static TRACKS: Mutex<Option<HashMap<usize, Track>>> = Mutex::new(None);
static SWEEPS: AtomicU64 = AtomicU64::new(0);
static DIRTY_PAGES: AtomicU64 = AtomicU64::new(0);
static LAST_LINE: Mutex<Option<std::time::Instant>> = Mutex::new(None);
static ANY: AtomicBool = AtomicBool::new(false);

fn with<R>(f: impl FnOnce(&mut HashMap<usize, Track>) -> R) -> R {
    let mut guard = TRACKS.lock().unwrap_or_else(|e| e.into_inner());
    f(guard.get_or_insert_with(HashMap::new))
}

/// The CPU's side of buffer `key` (`size` bytes) changed at `[from, to)`.
pub(crate) fn cpu_wrote(key: usize, size: usize, from: usize, to: usize) {
    if !enabled() || from >= to {
        return;
    }
    ANY.store(true, Ordering::Relaxed);
    with(|t| {
        let track = t.entry(key).or_insert_with(|| Track::new(size));
        for page in track.range(from, to) {
            bit_set(&mut track.cpu, page);
            if bit_set(&mut track.fresh, page) {
                DIRTY_PAGES.fetch_add(1, Ordering::Relaxed);
            }
        }
    });
}

/// Shaders were declared to write `[from, to)` of buffer `key`.
pub(crate) fn shader_wrote(key: usize, size: usize, from: usize, to: usize) {
    if !enabled() || from >= to {
        return;
    }
    ANY.store(true, Ordering::Relaxed);
    with(|t| {
        let track = t.entry(key).or_insert_with(|| Track::new(size));
        for page in track.range(from, to) {
            bit_set(&mut track.gpu, page);
        }
    });
}

/// Buffer `key` is gone.
pub(crate) fn forget(key: usize) {
    if !enabled() || !ANY.load(Ordering::Relaxed) {
        return;
    }
    with(|t| {
        t.remove(&key);
    });
}

/// The class of buffer `key` so far.
pub(crate) fn class(key: usize) -> Class {
    with(|t| t.get(&key).map_or(Class::Untouched, Track::class))
}

/// Whether the CPU wrote buffer `key` and no shader ever wrote any of it.
pub(crate) fn never_shader(key: usize) -> bool {
    class(key) == Class::NeverShader
}

/// Whether shaders were declared to write page `page` of buffer `key`.
pub(crate) fn page_shader_written(key: usize, page: usize) -> bool {
    with(|t| t.get(&key).is_some_and(|tr| bit_get(&tr.gpu, page)))
}

/// The pages of buffer `key` the CPU wrote since the last call (each once),
/// as page numbers.
pub(crate) fn take_dirty_pages(key: usize) -> Vec<usize> {
    with(|t| t.get_mut(&key).map_or_else(Vec::new, Track::drain))
}

impl Track {
    /// The pages written since the last drain, each once.
    fn drain(&mut self) -> Vec<usize> {
        let mut out = Vec::new();
        for (w, word) in self.fresh.iter_mut().enumerate() {
            let mut bits = std::mem::take(word);
            while bits != 0 {
                out.push(w * 64 + bits.trailing_zeros() as usize);
                bits &= bits - 1;
            }
        }
        out
    }
}

fn summarize(t: &HashMap<usize, Track>) -> Summary {
    let mut s = Summary::default();
    for track in t.values() {
        let c = index(track.class());
        s.buffers[c] += 1;
        s.bytes[c] += track.pages as u64 * PAGE as u64;
        let cpu = ones(&track.cpu);
        s.cpu_pages += cpu;
        s.shader_pages += ones(&track.gpu);
        s.cpu_pages_never_shader += track.cpu.iter().zip(&track.gpu).map(|(c, g)| u64::from((c & !g).count_ones())).sum::<u64>();
    }
    s
}

/// Once per submission (`shadow::card_dirty`'s sweep): counts it, and every
/// 5 s writes the line.
pub(crate) fn submission() {
    if !enabled() || !ANY.load(Ordering::Relaxed) {
        return;
    }
    let sweeps = SWEEPS.fetch_add(1, Ordering::Relaxed) + 1;
    let now = std::time::Instant::now();
    {
        let mut last = LAST_LINE.lock().unwrap_or_else(|e| e.into_inner());
        match *last {
            Some(at) if now.duration_since(at).as_secs() < 5 => return,
            _ => *last = Some(now),
        }
    }
    let dirty = DIRTY_PAGES.swap(0, Ordering::Relaxed);
    SWEEPS.store(0, Ordering::Relaxed);
    let s = with(|t| summarize(t));
    let mib = |b: u64| b as f64 / (1 << 20) as f64;
    tracing::info!(
        "page tracker: big buffers {} never written by shaders ({:.0} MiB), {} shader-only ({:.0} MiB), {} mixed ({:.0} MiB), {} untouched; \
         pages the CPU wrote {} ({:.0} MiB), of them never written by a shader {} ({:.0} MiB); pages shaders wrote {}; \
         CPU-dirty pages per submission {:.1} ({} submissions in 5 s)",
        s.buffers[1],
        mib(s.bytes[1]),
        s.buffers[2],
        mib(s.bytes[2]),
        s.buffers[3],
        mib(s.bytes[3]),
        s.buffers[0],
        s.cpu_pages,
        mib(s.cpu_pages * PAGE as u64),
        s.cpu_pages_never_shader,
        mib(s.cpu_pages_never_shader * PAGE as u64),
        s.shader_pages,
        dirty as f64 / sweeps.max(1) as f64,
        sweeps,
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    // The tracker's switch is read once from the environment; these tests
    // use `Track` directly, so they do not depend on it.
    #[test]
    fn classes_follow_who_wrote() {
        let mut t = Track::new(4 * PAGE);
        assert_eq!(t.class(), Class::Untouched);
        for p in t.range(0, PAGE + 1) {
            bit_set(&mut t.cpu, p);
        }
        assert_eq!(t.class(), Class::NeverShader);
        bit_set(&mut t.gpu, 3);
        assert_eq!(t.class(), Class::Mixed);
        let mut g = Track::new(PAGE);
        bit_set(&mut g.gpu, 0);
        assert_eq!(g.class(), Class::ShaderOnly);
    }

    #[test]
    fn a_range_covers_the_pages_it_touches_and_stops_at_the_end() {
        let t = Track::new(3 * PAGE);
        assert_eq!(t.range(0, 1), 0..1);
        assert_eq!(t.range(PAGE - 1, PAGE + 1), 0..2);
        assert_eq!(t.range(2 * PAGE, 10 * PAGE), 2..3);
        assert_eq!(t.range(9 * PAGE, 10 * PAGE), 3..3);
    }

    #[test]
    fn summary_counts_pages_no_shader_wrote() {
        let mut a = Track::new(130 * PAGE);
        for p in 0..130 {
            bit_set(&mut a.cpu, p);
        }
        for p in 64..70 {
            bit_set(&mut a.gpu, p);
        }
        let mut b = Track::new(2 * PAGE);
        bit_set(&mut b.cpu, 0);
        let mut m = HashMap::new();
        m.insert(1, a);
        m.insert(2, b);
        let s = summarize(&m);
        assert_eq!(s.buffers, [0, 1, 0, 1]);
        assert_eq!(s.cpu_pages, 131);
        assert_eq!(s.cpu_pages_never_shader, 125);
        assert_eq!(s.shader_pages, 6);
        assert_eq!(s.bytes[1], 2 * PAGE as u64);
    }

    #[test]
    fn dirty_pages_come_out_once() {
        let mut t = Track::new(200 * PAGE);
        for p in [0usize, 5, 64, 199] {
            bit_set(&mut t.fresh, p);
        }
        assert_eq!(t.drain(), vec![0, 5, 64, 199]);
        assert!(t.drain().is_empty());
    }
}
