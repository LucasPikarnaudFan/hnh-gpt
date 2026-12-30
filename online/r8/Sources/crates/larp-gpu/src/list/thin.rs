//! List calls that only write down their arguments (`LARP_DEFER_LISTS=1`);
//! what they mean is worked out by threads of ours, beside the title's.
//!
//! Why: the title's render workers spend most of their time inside our
//! translation of its list calls. An xperf at a heavy spot (12/07,
//! larp-r4-720p): six recording threads about 55% busy each, 72% of their
//! time inside larp and the driver below it, 28% in the title's own code;
//! the title's submitting thread hands them a phase of work and waits for
//! all of them (66% of its time), so the frame is that loop, while the rest
//! of a 36-thread processor sits idle. On the console such a call writes a
//! few words into the list's memory and the card reads them when the list
//! runs. So it is here now: a call appends its arguments (and copies of what
//! they point at) to a stream of words; threads of ours run the stream, call
//! by call and in order, through the list methods there were before, on a
//! list of ours ([`Recording::back`]) the title never sees. They begin while
//! the title still records (every [`CHUNK`] words are handed over), many
//! lists at a time. A submission waits until its lists are translated
//! (`crate::queue` takes the lists of ours in their place).
//!
//! The design is ReVictory's thin lists (`victory_gpu::list::thin`), made
//! for larp's lists without its line of submissions: the title's submitting
//! thread waits at its submission, and translates the list itself if no
//! thread of ours has begun it.
//!
//! What may be looked at later than before, and why that is all right: all
//! that the console's card looks at when the list runs (descriptor heaps,
//! tables, constants, upload memory, indirect arguments) must stay as it is
//! until the list has run. What D3D12 reads at the call is copied at the
//! call: the arrays and structures passed, and the render target, depth and
//! clear views, whose slots may be written again right after. What the
//! title's thread told us just before the call (a table it filled,
//! `crate::tablefill::noted`; a root view's size, `crate::rootsize`) is
//! taken at the call. A rewrite of a global block's table, once a frame,
//! excludes draws taking snapshots of that table until the rewrite ends
//! ([`drain`]). The rewrite puts a null entry there for a moment.
//!
//! A method not written down here still works: its function reaches the
//! list through `with_state` / `recording_host`, which wait until the stream so
//! far is translated and give it the list of ours ([`for_external`]).
//!
//! `LARP_DEFER_LISTS=auto`: lists are written down, and whether threads of
//! ours or the title's own translate them is tried and chosen while the
//! title runs ([`adapt`]).
//!
//! Size translators against the frame CPU pool and yield to streaming bursts.

use super::*;
use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering::*};
use std::sync::{Arc, Condvar, Mutex, OnceLock};

use crate::draw::{IndexView, VertexView};
use crate::host::hnh_tete::{self, Avance, Refus};
use crate::rt::hnh_derriere::{Lot, groupe::Groupe};
use windows::Win32::Foundation::RECT;
use windows::Win32::Graphics::Direct3D12::D3D12_VIEWPORT;

/// Words after which a stream is handed to the translating threads (384:
/// the best of 128, 384, 1024 and 4096 at a heavy spot).
const CHUNK: usize = 384;

fn chunk() -> usize {
    CHUNK
}

/// Translating threads with a lock of their own of each table ([`LOCKS`]);
/// more share the last.
const MOST_THREADS: usize = 32;

/// Whether list calls are only written down (`LARP_DEFER_LISTS=1`, with a
/// host device).
pub(crate) fn on() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| {
        let asked = std::env::var("LARP_DEFER_LISTS").ok().map(|v| v.trim().to_ascii_lowercase());
        let auto = asked.as_deref() == Some("auto");
        // Default ON in VODKA (benchmarked +6.8% city FPS, 100% GPU util); opt out via `LARP_DEFER_LISTS=0`/`off`.
        let enabled = match asked.as_deref() {
            Some("0" | "off" | "false" | "no") => false,
            _ => true,
        };
        if !enabled {
            return false;
        }
        // Asked for but no host device yet: said, so a tester does not take a run without it
        // for one with it (jfm1894 on #3863; every caller today comes after the device).
        if crate::host::host().is_none() {
            tracing::warn!(asked = asked.as_deref(), "LARP_DEFER_LISTS asked for before the host device was made: off for this run");
            return false;
        }
        let _ = AUTO.set(auto);
        start();
        true
    })
}

mod adapt;
mod hnh_coupe;
mod c29;
mod c29_queue;
mod c30;
mod c30_external;
mod c31_constants;
mod c31_finish;
mod c32_sched;
mod c32_roots;
mod gpt1912;
use crate::submitahead::c27_thin;
mod trace;
use trace::RecordingTrace;

/// `LARP_DEFER_LISTS=auto` ([`adapt`]).
static AUTO: OnceLock<bool> = OnceLock::new();
/// Whether threads of ours translate what is handed over now (always with
/// `LARP_DEFER_LISTS=1`; as [`adapt`] decides with `auto`).
static DEFERRING: AtomicBool = AtomicBool::new(true);
static ADAPT: Mutex<Option<adapt::Adapt>> = Mutex::new(None);

fn deferring() -> bool {
    DEFERRING.load(Relaxed)
}

#[inline]
fn c32_enabled() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| crate::c32_profile::selected("SCHED"))
}

/// A frame the title presented (`crate::host`'s meter): with
/// `LARP_DEFER_LISTS=auto`, tells [`adapt`], which may switch who translates.
pub(crate) fn frame(now: std::time::Instant) {
    c30::report();
    c30_external::report();
    c31_constants::report();
    c31_finish::report();
    let report_bind = crate::c32_profile::selected("BIND");
    if c32_enabled() || report_bind {
        static FRAMES: AtomicU64 = AtomicU64::new(0);
        if FRAMES.fetch_add(1, Relaxed) % 120 == 119 {
            if report_bind {
                let [total, packed, words, spans] = crate::c32_bind::stats();
                let direct = crate::c32_bind::direct_plans();
                tracing::info!("hnh c32 bind plans={} packed={} words={} spans={} direct_plans={}", total, packed, words, spans, direct);
            }
            if c32_enabled() {
                if c32_roots::enabled() {
                    tracing::info!("hnh c32 list roots cumulative locks_avoided={}", c32_roots::saved());
                }
                let [notify, claim, scan, refs] = c32_sched::counters();
                tracing::info!(
                    "hnh c32 sched cumulative notifications_avoided={} claims_avoided={} scans_avoided={} close_refs_avoided={}",
                    notify, claim, scan, refs
                );
            }
        }
    }
    if !AUTO.get().copied().unwrap_or(false) {
        return;
    }
    let mut adapt = held(&ADAPT);
    let adapt = adapt.get_or_insert_with(|| {
        tracing::info!("deferred lists (auto): trying threads of ours and the title's own in turn");
        adapt::Adapt::new(now)
    });
    let verdict = adapt.frame(now, crate::draw::drawn());
    DEFERRING.store(adapt.defer(), Relaxed);
    if let Some(v) = verdict {
        tracing::info!(
            ours = v.defer,
            pairs = v.pairs,
            ours_better_in = v.wins,
            score_ours_over_titles = format_args!("{:.3}", v.ratio),
            "deferred lists (auto): {} translate for the next {} s",
            if v.defer { "threads of ours" } else { "the title's threads" },
            adapt::HOLD.as_secs(),
        );
    }
}

fn held<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

/// Calls COM `IUnknown::AddRef` (vtable slot 1) on a non-null object pointer.
///
/// # Safety
/// `ptr` must be null or point to a live COM `Object` whose vtable slot 1 is `AddRef`.
#[inline]
unsafe fn com_add_ref(ptr: This) {
    if ptr.is_null() {
        return;
    }
    // SAFETY: every console/host COM object starts with a vtable pointer whose
    // slot 1 is `extern "system" fn(This) -> u32` (`AddRef`).
    let vtable = unsafe { (*ptr).table() };
    let add_ref: extern "system" fn(This) -> u32 = unsafe { std::mem::transmute(*vtable.add(1)) };
    add_ref(ptr);
}

/// Calls COM `IUnknown::Release` (vtable slot 2) on a non-null object pointer.
///
/// # Safety
/// `ptr` must match a prior [`com_add_ref`] call on a live COM `Object`.
#[inline]
unsafe fn com_release(ptr: This) {
    if ptr.is_null() {
        return;
    }
    let vtable = unsafe { (*ptr).table() };
    let release: extern "system" fn(This) -> u32 = unsafe { std::mem::transmute(*vtable.add(2)) };
    release(ptr);
}

fn release_refs(refs: Vec<usize>) {
    for ptr in refs {
        // SAFETY: every entry came from `Front::retain`, which called `com_add_ref`.
        unsafe { com_release(ptr as This) };
    }
}

// Opt-in for the private comparison only. Resolve the switch before taking
// Recording::inner. No change to ordering, number, or lifetime of COM pins.
#[inline]
fn reuse_thin_refs() -> bool {
    static REUSE: OnceLock<bool> = OnceLock::new();
    *REUSE.get_or_init(|| std::env::var("HNH_GPT_EXP_THIN_REFS").as_deref() == Ok("1"))
}

// Only keep scratch space between chunks of this recording. On 64-bit hosts
// a front retains at most 1 KiB, and no pin, between two such handovers.
const MAX_FRONT_REFS: usize = 128;

#[inline]
fn transfer_refs(recording: &mut Vec<usize>, front: &mut Vec<usize>, reuse: bool) {
    if front.is_empty() {
        return;
    }
    if !reuse {
        recording.extend(std::mem::take(front));
    } else if recording.capacity() == 0 {
        // The first allocation becomes the recording's storage, with no copy.
        std::mem::swap(recording, front);
    } else {
        // Only the backing allocation stays with the producer. Keep every
        // entry, including repeats, in the original release order.
        recording.append(front);
    }
}

#[inline]
fn trim_front_refs(front: &mut Vec<usize>, closed: bool) {
    debug_assert!(front.is_empty());
    if closed || front.capacity() > MAX_FRONT_REFS {
        *front = Vec::new();
    }
}

#[inline]
fn packed_lists_193() -> bool {
    static ENABLED: OnceLock<bool> = OnceLock::new();
    *ENABLED.get_or_init(|| std::env::var("HNH_GPT_193_THIN").as_deref() == Ok("1"))
}

// The stream format and the hand-over boundary are identical in both modes.
// Fill the spare words directly. Only the last partial word needs zero padding.
#[inline]
fn pack_command(words: &mut Vec<u64>, op: u64, args: &[u64], blobs: &[&[u8]], packed: bool) {
    let at = words.len();
    words.push(0);
    words.extend_from_slice(args);
    for &blob in blobs {
        let from = words.len();
        let count = blob.len().div_ceil(8);
        if packed {
            if count == 0 {
                continue;
            }
            words.reserve(count);
            let dst = &mut words.spare_capacity_mut()[..count];
            if blob.len() % 8 != 0 {
                dst[count - 1].write(0);
            }
            // SAFETY: reserve provides count whole u64s, and blob cannot
            // alias words. The copy initializes every byte except the tail
            // of a partial word, which was zeroed before publishing the len.
            unsafe {
                std::ptr::copy_nonoverlapping(blob.as_ptr(), dst.as_mut_ptr().cast(), blob.len());
                words.set_len(from + count);
            }
        } else {
            words.resize(from + count, 0);
            // SAFETY: the words just made hold the bytes; plain data.
            unsafe {
                std::ptr::copy_nonoverlapping(blob.as_ptr(), words.as_mut_ptr().add(from).cast(), blob.len())
            };
        }
    }
    words[at] = op | ((words.len() - at - 1) as u64) << 16;
}

/// What a title list keeps: the recording being written and its words not
/// handed over yet.
#[derive(Default)]
pub(super) struct Front {
    recording: Option<Arc<Recording>>,
    words: Vec<u64>,
    /// COM objects (`Pipeline`, `Resource`, `Heap`, `Signature`, ...) referenced
    /// by `words` that have been `AddRef`d on the title thread and will move
    /// into [`Recording`]'s `inner.refs` at [`Self::hand_over`].
    refs: Vec<usize>,
    /// Last object retained for this recording (avoids redundant atomics on
    /// repeated binds of the same PSO/heap).
    last_ref: usize,
    closed: bool,
    submitted: bool,
    /// Blocks [`allocate_upload`] handed out while nothing was recorded (the
    /// list closed): kept until the next reset, as without the deferral.
    unrecorded: Vec<Vec<u8>>,
    /// HNH ([`structures`]): the last batches of structures written down, and the chunks handed over with
    /// them ([`Recording::handed`]).
    groupe: Option<(u64, Arc<Groupe>)>,
}

impl Drop for Front {
    fn drop(&mut self) {
        self.leave();
    }
}

impl Front {
    /// Pins a COM object pointer (`Pipeline`, `Resource`, `Heap`, `Signature`, ...)
    /// until this recording finishes translating or drops, preventing UAF on
    /// `larp-list-*` translator threads if the title frees the object early.
    #[inline]
    fn retain(&mut self, ptr: This) {
        if self.closed || self.recording.is_none() || ptr.is_null() {
            return;
        }
        let addr = ptr as usize;
        if addr == self.last_ref {
            return;
        }
        // SAFETY: title is actively passing this COM pointer into a list call.
        unsafe { com_add_ref(ptr) };
        self.refs.push(addr);
        self.last_ref = addr;
    }

    /// Lets go of the recording there is: one never submitted is not run
    /// any further (its calls are passed over).
    fn leave(&mut self) {
        if let Some(recording) = self.recording.take()
            && !self.submitted
        {
            recording.abandoned.store(true, Release);
        }
        // Only this unfinished chunk is still ours. Handed-off chunks move
        // out of self.words and their uploads belong to the translator.
        for (op, args) in commands(&self.words) {
            if op == UPLOAD {
                // SAFETY: allocate_upload records each owned box exactly once.
                unsafe { drop(Box::from_raw(args[0] as *mut Upload)) };
            } else if op == STRUCTURES {
                // SAFETY: as above, by [`structures`].
                unsafe { Arc::from_raw(args[0] as *const Groupe) }.jeter();
            } else if op == TAILLE {
                // SAFETY: as above, by [`taille_ecrite`].
                drop(unsafe { Box::from_raw(args[1] as *mut Taille) });
            }
        }
        self.words.clear();
        self.groupe = None;
        self.last_ref = 0;
        let refs = std::mem::take(&mut self.refs);
        if !refs.is_empty() {
            release_refs(refs);
        }
    }

    /// Begins a recording, with `pipeline` bound.
    pub(super) fn begin(&mut self, kind: u32, pipeline: This) {
        self.leave();
        if self.words.capacity() == 0 {
            self.words = take_word_buf();
        }
        let recording = Arc::new(Recording::new(kind));
        self.recording = Some(recording);
        self.unrecorded.clear();
        self.closed = false;
        self.submitted = false;
        crate::cardzones::hnh_etapes::liste_neuve();
        self.retain(pipeline);
        crate::pipeline::hint196(pipeline);
        self.put(RESET, &[pipeline as u64]);
    }

    #[inline]
    fn put(&mut self, op: u64, args: &[u64]) {
        if self.closed || self.recording.is_none() {
            return;
        }
        self.words.push(op | (args.len() as u64) << 16);
        self.words.extend_from_slice(args);
        if self.words.len() >= chunk() {
            self.hand_over();
        }
    }

    /// [`Self::put`] of some words and then the bytes of some things.
    #[inline]
    fn put_with(&mut self, op: u64, args: &[u64], blobs: &[&[u8]]) {
        self.put_payload(op, args, blobs, packed_lists_193());
    }

    fn put_payload(&mut self, op: u64, args: &[u64], blobs: &[&[u8]], packed: bool) {
        if self.closed || self.recording.is_none() {
            return;
        }
        pack_command(&mut self.words, op, args, blobs, packed);
        if self.words.len() >= chunk() {
            self.hand_over();
        }
    }

    fn hand_over(&mut self) {
        self.hand_over_impl(false);
    }

    fn hand_over_impl(&mut self, external_wait: bool) {
        let Some(recording) = &self.recording else { return };
        if self.words.is_empty() {
            return;
        }
        // Closed fronts will not record again until `begin()`; leave them empty
        // instead of holding a warm 5 KiB chunk buffer idle on every closed list.
        let mut words = if self.closed {
            std::mem::take(&mut self.words)
        } else {
            std::mem::replace(&mut self.words, take_word_buf())
        };
        // HNH (`LARP_CARD_TIMES`): which of the title's phases wrote it.
        if let Some(phase) = crate::cardzones::hnh_etapes::du_morceau() {
            words.splice(0..0, [PHASE, phase]);
        }
        let word_count = words.len() as u64;
        recording.c23.hand(words.len());
        let reuse = self.refs.capacity() != 0 && reuse_thin_refs();
        let schedule = {
            let mut inner = held(&recording.inner);
            inner.chunks.push(words);
            inner.advance_by(&recording.handed_words, word_count);
            inner.advance(&recording.handed);
            transfer_refs(&mut inner.refs, &mut self.refs, reuse);
            let newly_scheduled = !std::mem::replace(&mut inner.scheduled, true);
            if newly_scheduled && let Some(t) = inner.trace_mut() {
                t.queued = Some(std::time::Instant::now());
            }
            newly_scheduled
        };
        if reuse {
            // Discard oversize scratch allocations outside the recording lock.
            trim_front_refs(&mut self.refs, self.closed);
        }
        if !schedule {
            // A thread (of ours, or the title's) is on it and takes this
            // chunk too, in order.
            return;
        }
        // Not deferring: translated here, at once, as without the deferral
        // ([`adapt`]). Not while this thread rewrites a global table: the
        // translation would wait for the rewrite it is inside.
        if translate_inline(deferring(), REWRITING.get(), stream_pressure) {
            recording.clone().run_guarded();
            return;
        }
        // for_external immediately waits and tries to reclaim this exact
        // job. Only the thread that set scheduled under inner may skip READY.
        // Neither inner nor READY is held here, and the wait still checks the
        // handed target.
        if external_wait && c30_external::can_run(REWRITING.get(), TRANSLATOR.get()) {
            recording.clone().run_guarded();
            c30_external::completed();
            return;
        }
        c27_thin::queued(&recording.ready_c27_us);
        let wake = {
            let mut ready = held(&READY);
            if recording.required.load(Acquire) {
                ready.queue.push_front(recording.clone());
            } else {
                ready.queue.push_back(recording.clone());
            }
            ready.idle != 0
        };
        if wake {
            WORK.notify_one();
        }
    }

    fn close(&mut self) {
        if self.closed {
            return;
        }
        if let Some(recording) = &self.recording { recording.c23.close(); }
        self.put(CLOSE, &[]);
        self.closed = true;
        self.hand_over();
    }
}

/// Streams' memory to use again.
static WORDS: Mutex<Pool> = Mutex::new(Pool::new());

/// The most bytes of streams [`WORDS`] keeps: a stream is usually made with
/// `chunk() + 256` words (5 KiB), so 1,024 of them are 5 MiB. Without a
/// ceiling in bytes, 1,024 streams grown to `16 * CHUNK` words would be kept
/// for good (48 MiB).
const POOL_BYTES: usize = 8 << 20;

/// Streams kept to use again, at most 1,024 and [`POOL_BYTES`].
struct Pool {
    streams: Vec<Vec<u64>>,
    bytes: usize,
}

impl Pool {
    const fn new() -> Self {
        Pool { streams: Vec::new(), bytes: 0 }
    }

    fn take(&mut self) -> Option<Vec<u64>> {
        let s = self.streams.pop()?;
        self.bytes -= s.capacity() * 8;
        Some(s)
    }

    /// Move a stream into the pool only if it fits.
    fn keep(&mut self, s: &mut Vec<u64>) {
        let bytes = s.capacity() * 8;
        if self.streams.len() < 1024 && s.capacity() <= 16 * CHUNK && self.bytes + bytes <= POOL_BYTES {
            s.clear();
            self.bytes += bytes;
            self.streams.push(std::mem::take(s));
        }
    }
}

/// Thread-local word-buffer cache so recording & translator threads recycle
/// 384-word chunks without hitting the global `WORDS` mutex on every hand-over.
const TLS_WORDS_MAX: usize = 8;
const TLS_WORDS_BATCH: usize = 4;

thread_local! {
    static TLS_WORDS: std::cell::RefCell<Vec<Vec<u64>>> = const { std::cell::RefCell::new(Vec::new()) };
}

fn take_word_buf() -> Vec<u64> {
    if let Ok(Some(buf)) = TLS_WORDS.try_with(|c| c.borrow_mut().pop()) {
        return buf;
    }
    let mut pulled = [const { None }; TLS_WORDS_BATCH];
    let mut n = 0;
    {
        let mut pool = held(&WORDS);
        while n < TLS_WORDS_BATCH {
            if let Some(s) = pool.take() {
                pulled[n] = Some(s);
                n += 1;
            } else {
                break;
            }
        }
    }
    if n == 0 {
        return Vec::with_capacity(chunk() + 256);
    }
    let first = pulled[0].take().unwrap();
    if n > 1 {
        let _ = TLS_WORDS.try_with(|c| {
            let mut local = c.borrow_mut();
            for slot in &mut pulled[1..n] {
                if let Some(s) = slot.take() {
                    local.push(s);
                }
            }
        });
    }
    first
}

fn give_back(streams: Vec<Vec<u64>>) {
    give_back_to(streams, &WORDS);
}

fn give_back_to(streams: Vec<Vec<u64>>, pool: &Mutex<Pool>) {
    if streams.is_empty() {
        return;
    }
    let mut streams = streams.into_iter();
    let kept_local = TLS_WORDS.try_with(|c| {
        let mut local = c.borrow_mut();
        while local.len() < TLS_WORDS_MAX {
            let Some(mut s) = streams.next() else { break };
            if s.capacity() <= 16 * CHUNK {
                s.clear();
                local.push(s);
            }
        }
    });
    if kept_local.is_ok() && streams.len() != 0 {
        let mut words = held(pool);
        // Leave rejected buffers in the iterator to be freed after unlocking.
        for s in streams.as_mut_slice() {
            words.keep(s);
        }
    }
}

/// Ready queue plus sleeping-worker count under one mutex so `hand_over()` and
/// `promote_pending()` skip `WakeConditionVariable` when every worker is busy
/// without any lost-wakeup window.
struct ReadyQueue {
    queue: VecDeque<Arc<Recording>>,
    idle: usize,
}

impl ReadyQueue {
    const fn new() -> Self {
        Self { queue: VecDeque::new(), idle: 0 }
    }
}

/// Recordings with words to translate, waiting for a thread.
static READY: Mutex<ReadyQueue> = Mutex::new(ReadyQueue::new());
static WORK: Condvar = Condvar::new();

// Ordinary hand-offs stay FIFO. When a blocking submission is waiting, a worker
// draining a non-required background list yields at the very next chunk boundary
// (1 chunk) so required work never waits behind multi-chunk future-frame lists.
const WORKER_QUANTUM: usize = 1;
static SUBMITTING: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

fn default_on_flag(asked: Option<&str>) -> bool {
    !asked.map(str::trim).is_some_and(|v| {
        v == "0"
            || v.eq_ignore_ascii_case("off")
            || v.eq_ignore_ascii_case("false")
            || v.eq_ignore_ascii_case("no")
    })
}

fn opt_in_flag(asked: Option<&str>) -> bool {
    asked.map(str::trim).is_some_and(|v| {
        v == "1"
            || v.eq_ignore_ascii_case("on")
            || v.eq_ignore_ascii_case("true")
            || v.eq_ignore_ascii_case("yes")
    })
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
enum Pressure {
    Calm = 0,
    Active = 1,
    Critical = 2,
}

fn can_shed(logical: usize, physical: usize, background: usize) -> bool {
    background == 0 && (logical <= 12 || (1..=6).contains(&physical))
}

fn translate_inline(defer: bool, rewriting: bool, pressure: impl FnOnce() -> Pressure) -> bool {
    !rewriting && (!defer || pressure() == Pressure::Critical)
}

#[derive(Default)]
#[repr(align(64))]
struct StreamPressure {
    // Oldest queue timestamp in ms, urgent flag and depth (saturated at 16).
    reads: AtomicU64,
    detiles: AtomicUsize,
    // Low two bits are Pressure. Upper bits hold the step-down deadline.
    state: AtomicU64,
}

#[cfg(not(test))]
fn stream() -> &'static StreamPressure {
    static STREAM: StreamPressure = StreamPressure {
        reads: AtomicU64::new(0),
        detiles: AtomicUsize::new(0),
        state: AtomicU64::new(0),
    };
    &STREAM
}

// Queue tests run concurrently. Keep each producer's pressure local to its
// test and carry the same counter to any consumer that drops its marker.
#[cfg(test)]
fn stream() -> Arc<StreamPressure> {
    thread_local! {
        static STREAM: Arc<StreamPressure> = Arc::default();
    }
    STREAM.with(Arc::clone)
}

// Opt-in (default off): VIrage A/B on 6C/12T + 8 GB VRAM measured inline
// shedding + worker capping retaining ~400 MB extra RT/Bind VRAM and costing
// 3-4% city FPS, while default off delivers +7.15% fast-drive FPS and -41%
// severe hitches from the rest of the #1896 fixes.
pub fn stream_enabled() -> bool {
    static ENABLED: OnceLock<bool> = OnceLock::new();
    *ENABLED.get_or_init(|| opt_in_flag(std::env::var("LARP_THIN_STREAM_YIELD").ok().as_deref()))
}

fn stream_ms(at: std::time::Instant) -> u64 {
    static START: OnceLock<std::time::Instant> = OnceLock::new();
    at.saturating_duration_since(*START.get_or_init(|| at)).as_millis() as u64
}

impl StreamPressure {
    fn publish(&self, waiting: usize, oldest: u64, urgent: bool) {
        let reads = if waiting == 0 { 0 } else {
            (oldest << 6) | (u64::from(urgent) << 5) | waiting.min(16) as u64
        };
        self.reads.store(reads, Release);
    }

    // Re-evaluate on reads as well as writes: a staging stall ages even when
    // no worker is running, and an empty queue has no later event to clear it.
    fn sample(&self, now: u64, enabled: bool, shed: bool) -> Pressure {
        if !enabled || !shed {
            return Pressure::Calm;
        }
        let mut old = self.state.load(Acquire);
        loop {
            let reads = self.reads.load(Acquire);
            let waiting = reads & 31;
            let urgent = reads & 32 != 0;
            let age = if waiting != 0 { now.saturating_sub(reads >> 6) } else { 0 };
            let detiles = self.detiles.load(Acquire);
            let critical = age >= 40 || waiting >= 16 || urgent && age >= 15 || detiles >= 24;
            let active = waiting >= 4 || age >= 12 || detiles >= 8;
            let quiet = waiting < 2 && age < 8 && detiles < 4;
            let deadline = old >> 2;
            let (level, until) = if critical {
                (Pressure::Critical, 0)
            } else if old & 3 == 2 && (age >= 15 || waiting >= 4 || detiles >= 4) {
                (Pressure::Critical, 0)
            } else if old & 3 == 2 && (deadline == 0 || now < deadline) {
                (Pressure::Critical, if deadline == 0 { now + 200 } else { deadline })
            } else if active || old != 0 && !quiet {
                (Pressure::Active, 0)
            } else if old != 0 {
                let end = match (old & 3, deadline) {
                    (2, t) => t + 150,
                    (_, 0) => now + 150,
                    (_, t) => t,
                };
                if now < end { (Pressure::Active, end) } else { (Pressure::Calm, 0) }
            } else {
                (Pressure::Calm, 0)
            };
            let new = (until << 2) | level as u64;
            if new == old {
                return level;
            }
            match self.state.compare_exchange_weak(old, new, AcqRel, Acquire) {
                Ok(_) => return level,
                Err(actual) => old = actual,
            }
        }
    }

    #[inline]
    fn pressure(&self) -> Pressure {
        if self.state.load(Acquire) == 0 && self.reads.load(Acquire) == 0 && self.detiles.load(Acquire) < 8 {
            return Pressure::Calm;
        }
        // Gate all three consumers together: admission, chunk yields and
        // boost limits. Check the placement hint even if it arrived late.
        let (physical, background) = TOPOLOGY.get().copied().unwrap_or_default();
        let shed = can_shed(frame_threads(), physical, background);
        self.sample(stream_ms(std::time::Instant::now()), stream_enabled(), shed)
    }
}

#[inline]
fn stream_pressure() -> Pressure {
    stream().pressure()
}

/// Called with the DirectStorage scheduler locked. Never acquire READY or
/// initialize the device here. Keep the timestamp so queue age keeps advancing.
/// Returns the same feature switch for the reader's urgent boost.
pub fn update_dstorage_pressure(waiting: usize, oldest: Option<std::time::Instant>, urgent: bool) -> bool {
    let enabled = stream_enabled();
    if enabled {
        let bus = stream();
        bus.publish(waiting, oldest.map_or(0, stream_ms), urgent);
        bus.pressure();
    }
    enabled
}

/// A zero-sized queue entry marker. Dequeue and queue destruction both
/// release the count. Failed or inline submissions never acquire it.
pub(crate) struct DetileQueued {
    #[cfg(test)]
    bus: Arc<StreamPressure>,
}

impl DetileQueued {
    pub(crate) fn new() -> Self {
        let bus = stream();
        if stream_enabled() && matches!(bus.detiles.fetch_add(1, AcqRel), 0 | 3 | 7 | 23) {
            bus.pressure();
        }
        Self {
            #[cfg(test)]
            bus,
        }
    }
}

impl Drop for DetileQueued {
    fn drop(&mut self) {
        #[cfg(test)]
        let bus = &self.bus;
        #[cfg(not(test))]
        let bus = stream();
        if stream_enabled() && matches!(bus.detiles.fetch_sub(1, AcqRel), 1 | 4 | 8 | 24) {
            bus.pressure();
        }
    }
}

fn early_priority() -> bool {
    static ENABLED: OnceLock<bool> = OnceLock::new();
    *ENABLED.get_or_init(|| {
        default_on_flag(std::env::var("LARP_THIN_EARLY_PRIORITY").ok().as_deref())
    })
}

// Opt in only on the two-stage submitter. Early priority (VODKA 0.7.6, on
// unless `LARP_THIN_EARLY_PRIORITY=0`) takes precedence over this experiment:
// the two policies never run together.
fn hnh_active_batch() -> bool {
    static ENABLED: OnceLock<bool> = OnceLock::new();
    *ENABLED.get_or_init(|| {
        !early_priority() && matches!(
            std::env::var("LARP_HNH_THIN_ACTIVE").ok().as_deref().map(str::trim),
            Some("1" | "on" | "true")
        )
    })
}

static HNH_ACTIVE_HANDOFFS: AtomicU64 = AtomicU64::new(0);

// Bench only. This flag does not change the duration or predicate of any wait.
fn c27_no_rescan() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| matches!(std::env::var("LARP_HNH_C27_THIN_DRAIN").as_deref(), Ok("1")))
}

#[inline]
fn c29_queue_enabled() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| {
        let enabled = c29_queue::allowed(|k| std::env::var(k).ok());
        if enabled {
            tracing::info!("hnh c29 queue enabled=true");
        }
        enabled
    })
}

#[inline]
fn c27_sealed(marked: bool, early: bool, active: bool) -> bool {
    marked || (!early && !active)
}

struct Submission;

impl Submission {
    fn begin() -> Self {
        SUBMITTING.fetch_add(1, AcqRel);
        Self
    }
}

impl Drop for Submission {
    fn drop(&mut self) {
        SUBMITTING.fetch_sub(1, Release);
    }
}

// Copy and compute signals can unblock another queue. Preserve FIFO ties
// (and FIFO within each class when the size heuristic is disabled).
fn work_key(r: &Recording, by_size: bool) -> (bool, u64) {
    (r.kind != 0, if by_size { r.remaining_work() } else { 0 })
}

fn take_required(ready: &mut VecDeque<Arc<Recording>>, by_size: bool) -> Option<Arc<Recording>> {
    let (index, _) = ready.iter().enumerate()
        .filter(|(_, r)| r.required.load(Acquire))
        .min_by_key(|(_, r)| std::cmp::Reverse(work_key(r, by_size)))?;
    ready.remove(index)
}

fn take_ready(ready: &mut VecDeque<Arc<Recording>>, submitting: bool, by_size: bool) -> Option<Arc<Recording>> {
    if submitting && let Some(required) = take_required(ready, by_size) {
        return Some(required);
    }
    ready.pop_front()
}

// Called with the current recording's inner lock, before taking its next
// chunk. The old owner stops translating it here. The new owner will see
// scheduled=true, the published back list and the remaining chunks in order.
fn handoff(
    ready: &mut VecDeque<Arc<Recording>>,
    current: &Arc<Recording>,
    by_size: bool,
) -> Option<Arc<Recording>> {
    if current.required.load(Acquire) || current.waiters.load(Acquire) != 0 {
        return None;
    }
    let next = take_required(ready, by_size)?;
    if hnh_active_batch() {
        HNH_ACTIVE_HANDOFFS.fetch_add(1, Relaxed);
    }
    c27_thin::queued(&current.ready_c27_us);
    ready.push_back(current.clone());
    Some(next)
}

/// Translator priority policy (`LARP_THIN_PRIORITY`):
/// - `Demand` (default / `demand` / `auto`): steady-state `NORMAL` (0) so idle or
///   background list translation never preempts title job/recording threads on busy
///   6C/8C CPUs (#2091), with instant priority inheritance to `ABOVE_NORMAL` (+1)
///   only while translating a `required` recording for a blocked submission (or a
///   recording a waiter is actively blocked on).
/// - `Normal` (`0` / `normal` / `off`): strictly `NORMAL` (0) at all times.
/// - `NormalUnthrottled` (`normal-unthrottled`): normal priority with the default power request.
/// - `AboveNormal` (`1` / `on` / `above` / `always`): `ABOVE_NORMAL` (+1) for all chunks within the streaming cap.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum PriorityMode {
    Normal,
    NormalUnthrottled,
    Demand,
    AboveNormal,
}

impl PriorityMode {
    fn parse(asked: Option<&str>) -> Self {
        match asked.map(str::trim) {
            Some("0" | "normal" | "off" | "NORMAL" | "OFF") => Self::Normal,
            Some(
                "1" | "on" | "true" | "above" | "above_normal" | "always" | "ON" | "TRUE" | "ABOVE" | "ABOVE_NORMAL"
                | "ALWAYS",
            ) => Self::AboveNormal,
            Some(s) if s.eq_ignore_ascii_case("normal-unthrottled") => Self::NormalUnthrottled,
            _ => Self::Demand,
        }
    }

    fn disable_throttling(self) -> bool {
        self != Self::Normal
    }

    fn peak_priority(self) -> i32 {
        match self {
            Self::Normal | Self::NormalUnthrottled => 0,
            Self::Demand | Self::AboveNormal => 1,
        }
    }

    fn label(self) -> &'static str {
        match self {
            Self::Normal => "normal",
            Self::NormalUnthrottled => "normal-unthrottled",
            Self::Demand => "demand_above_normal",
            Self::AboveNormal => "above_normal",
        }
    }
}

fn priority_mode() -> PriorityMode {
    static MODE: OnceLock<PriorityMode> = OnceLock::new();
    *MODE.get_or_init(|| PriorityMode::parse(std::env::var("LARP_THIN_PRIORITY").ok().as_deref()))
}

#[inline]
pub(crate) fn pack_owner(slot: usize, epoch: u64) -> u64 {
    if slot >= 255 { return 0; }
    ((slot as u64) + 1) | (epoch << 8)
}

#[inline]
pub(crate) fn unpack_owner(packed: u64) -> Option<(usize, u64)> {
    let tag = (packed & 0xff) as usize;
    if tag == 0 {
        return None;
    }
    Some((tag - 1, packed >> 8))
}

#[cfg(windows)]
fn duplicate_current_thread_handle() -> usize {
    use windows_sys::Win32::Foundation::{DUPLICATE_SAME_ACCESS, DuplicateHandle, HANDLE};
    use windows_sys::Win32::System::Threading::{GetCurrentProcess, GetCurrentThread, THREAD_SET_INFORMATION};
    let mut handle: HANDLE = std::ptr::null_mut();
    // SAFETY: pseudo-handles refer to the current process/thread. The slot
    // owns the duplicate until the worker registration drops.
    let ok = unsafe {
        let proc = GetCurrentProcess();
        DuplicateHandle(
            proc,
            GetCurrentThread(),
            proc,
            &raw mut handle,
            // HNH: and what moving it to other cores asks for, when they are lent (none otherwise).
            THREAD_SET_INFORMATION | crate::hnh_attendue::droits(),
            0,
            0,
        )
    };
    if ok != 0 {
        return handle as usize;
    }
    let ok = unsafe {
        let proc = GetCurrentProcess();
        DuplicateHandle(proc, GetCurrentThread(), proc, &raw mut handle, 0, 0, DUPLICATE_SAME_ACCESS)
    };
    if ok != 0 { handle as usize } else { 0 }
}

#[cfg(not(windows))]
fn duplicate_current_thread_handle() -> usize {
    0
}

#[cfg(windows)]
fn set_thread_priority_os(handle: usize, is_self: bool, above_normal: bool) -> bool {
    use windows_sys::Win32::Foundation::HANDLE;
    use windows_sys::Win32::System::Threading::{
        GetCurrentThread, SetThreadPriority, THREAD_PRIORITY_ABOVE_NORMAL, THREAD_PRIORITY_NORMAL,
    };
    let target: HANDLE = if handle != 0 {
        handle as HANDLE
    } else if is_self {
        // SAFETY: pseudo-handle used synchronously on the calling thread.
        unsafe { GetCurrentThread() }
    } else {
        return false;
    };
    let level = if above_normal { THREAD_PRIORITY_ABOVE_NORMAL } else { THREAD_PRIORITY_NORMAL };
    // SAFETY: `target` is either this thread's pseudo-handle or a live worker handle.
    unsafe { SetThreadPriority(target, level) != 0 }
}

#[cfg(not(windows))]
fn set_thread_priority_os(_handle: usize, _is_self: bool, _above_normal: bool) -> bool {
    false
}

pub(crate) struct WorkerRegistration<'a>(&'a WorkerSlot);

impl Drop for WorkerRegistration<'_> {
    fn drop(&mut self) {
        // Serialize removal with external SetThreadPriority calls. No stale
        // waiter can reach a closed (possibly recycled) handle.
        let handle = std::mem::take(&mut held(&self.0.ctrl).handle);
        #[cfg(windows)]
        if handle != 0 {
            // SAFETY: this is the unique duplicate removed from the slot.
            unsafe { windows_sys::Win32::Foundation::CloseHandle(handle as _) };
        }
    }
}

struct WorkerCtrl {
    handle: usize,
    boosted: bool,
    /// HNH (`LARP_HNH_ATTENDUE_RAPIDE`): the fast cores, lent by the thread about to sleep for this worker
    /// ([`WorkerSlot::preter`]), and given back with the priority.
    pret: crate::hnh_attendue::Pret,
}

/// Per-worker priority-inheritance slot.
///
/// `epoch` is even while the worker is between recordings and odd while it is
/// translating one. External callers (`submitted()`, `Recording::wait()`) can
/// safely raise a preempted worker mid-chunk by matching its active odd `epoch`,
/// using Dekker `SeqCst` ordering so a finishing worker cannot miss the boost.
#[repr(align(64))]
pub(crate) struct WorkerSlot {
    epoch: AtomicU64,
    boosted: AtomicBool,
    ctrl: Mutex<WorkerCtrl>,
}

impl WorkerSlot {
    pub(crate) const fn new() -> Self {
        Self {
            epoch: AtomicU64::new(0),
            boosted: AtomicBool::new(false),
            ctrl: Mutex::new(WorkerCtrl { handle: 0, boosted: false, pret: crate::hnh_attendue::Pret::new() }),
        }
    }

    pub(crate) fn register_current_thread(&self) -> WorkerRegistration<'_> {
        let mut ctrl = held(&self.ctrl);
        debug_assert_eq!(ctrl.handle, 0);
        ctrl.handle = duplicate_current_thread_handle();
        WorkerRegistration(self)
    }

    #[inline]
    pub(crate) fn is_boosted(&self) -> bool {
        // After end_recording(), even the gate before dropping READY must
        // participate in the booster's SeqCst ordering.
        self.boosted.load(SeqCst)
    }

    // A requested compile starts at NORMAL. An earlier waiter may already
    // have raised it while the worker was leaving the queue lock.
    pub(crate) fn if_unboosted(&self, run: impl FnOnce()) {
        let ctrl = held(&self.ctrl);
        if !ctrl.boosted {
            run();
        }
    }

    pub(crate) fn begin_recording(&self) -> u64 {
        self.epoch.fetch_add(1, SeqCst) + 1
    }

    pub(crate) fn end_recording(&self) {
        self.epoch.fetch_add(1, SeqCst);
    }

    fn boost_if_epoch(&self, ep: u64, is_self: bool, blocked: bool) -> bool {
        self.boost_if_epoch_with(ep, is_self, |handle, own, above| {
            let limit = boost_limit(stream_pressure(), blocked);
            reserve_boost(&BOOSTED_WORKERS, limit, || set_thread_priority_os(handle, own, above))
        })
    }

    pub(crate) fn boost_if_epoch_with(
        &self,
        ep: u64,
        is_self: bool,
        set_prio: impl FnOnce(usize, bool, bool) -> bool,
    ) -> bool {
        if ep & 1 == 0 || self.epoch.load(Acquire) != ep || self.boosted.load(Acquire) {
            return false;
        }
        let mut ctrl = held(&self.ctrl);
        if ctrl.boosted || self.epoch.load(SeqCst) != ep {
            return false;
        }
        // Publish `boosted` before re-checking `epoch` (Dekker ordering): if
        // the worker finishes `ep` after this point, its subsequent `ensure_normal`
        // observes the boost and attempts to restore NORMAL once this lock drops.
        self.boosted.store(true, SeqCst);
        if self.epoch.load(SeqCst) != ep {
            self.boosted.store(false, Release);
            return false;
        }
        if set_prio(ctrl.handle, is_self, true) {
            ctrl.boosted = true;
            true
        } else {
            self.boosted.store(false, Release);
            false
        }
    }

    /// HNH (`LARP_HNH_ATTENDUE_RAPIDE`): the calling thread is about to sleep until this worker has translated
    /// its recording `ep`: the fast cores are its, alone for now (true: [`Self::elargir`] is due). Only with
    /// the priority: whoever takes that back, under the same lock, gives them back too ([`Self::ensure_normal_with`]),
    /// also when the recording ends between the question and here.
    fn preter(&self, ep: u64) -> bool {
        if ep & 1 == 0 || self.epoch.load(SeqCst) != ep || !self.is_boosted() {
            return false;
        }
        let mut ctrl = held(&self.ctrl);
        if !ctrl.boosted || self.epoch.load(SeqCst) != ep {
            return false;
        }
        let handle = ctrl.handle;
        ctrl.pret.donner(handle)
    }

    /// HNH: a little after [`Self::preter`], the other cores too: a worker still waiting for a fast one goes on
    /// where it was (nothing if it has given them back).
    fn elargir(&self) {
        let mut ctrl = held(&self.ctrl);
        let handle = ctrl.handle;
        ctrl.pret.elargir(handle);
    }

    fn ensure_normal(&self) -> bool {
        self.ensure_normal_with(|handle, own, above| {
            if !set_thread_priority_os(handle, own, above) {
                return false;
            }
            BOOSTED_WORKERS.fetch_sub(1, AcqRel);
            true
        })
    }

    fn demote_excess(&self, count: &AtomicUsize, limit: usize, set_prio: impl FnMut(usize, bool, bool) -> bool) {
        // Claim the reduction before entering the OS. A failed restore still
        // owns its boost, including when both handle attempts failed.
        if claim_excess(count, limit) && !self.ensure_normal_with(set_prio) {
            count.fetch_add(1, AcqRel);
        }
    }

    pub(crate) fn ensure_normal_with(&self, mut set_prio: impl FnMut(usize, bool, bool) -> bool) -> bool {
        if !self.is_boosted() {
            return false;
        }
        let mut ctrl = held(&self.ctrl);
        if !ctrl.boosted {
            self.boosted.store(false, Release);
            return false;
        }
        // Only this worker restores its own priority. A zero handle selects
        // GetCurrentThread, also used directly when duplication failed.
        let restored =
            set_prio(ctrl.handle, true, false) || (ctrl.handle != 0 && set_prio(0, true, false));
        if !restored {
            // Keep the boost recorded for a later work cycle. The idle path
            // must still park even if the OS keeps rejecting both handles.
            drop(ctrl);
            static WARNED: std::sync::Once = std::sync::Once::new();
            WARNED.call_once(|| {
                tracing::warn!("could not restore worker priority")
            });
            return false;
        }
        ctrl.boosted = false;
        ctrl.pret.rendre();
        self.boosted.store(false, Release);
        true
    }
}

static WORKER_SLOTS: [WorkerSlot; MOST_THREADS] = [const { WorkerSlot::new() }; MOST_THREADS];

struct OwnerGuard<'a> {
    owner: &'a AtomicU64,
    worker: &'a WorkerSlot,
    token: u64,
}

impl Drop for OwnerGuard<'_> {
    fn drop(&mut self) {
        // Handoff or rescheduling can publish a successor before we unwind.
        let _ = self.owner.compare_exchange(self.token, 0, Release, Relaxed);
        self.worker.end_recording();
    }
}

static BOOSTED_WORKERS: AtomicUsize = AtomicUsize::new(0);
static ACTIVE_WORKERS: AtomicUsize = AtomicUsize::new(0);

fn claim_excess(count: &AtomicUsize, limit: usize) -> bool {
    count.fetch_update(AcqRel, Acquire, |n| (n > limit).then(|| n - 1)).is_ok()
}

// One admission spans any number of handoffs. A pressure yield returns
// the admission under READY so the next worker sees the reduced count.
struct ActiveWorker {
    slot: usize,
    counted: bool,
}

impl ActiveWorker {
    fn admit(slot: usize) -> Self {
        ACTIVE_WORKERS.fetch_add(1, AcqRel);
        Self { slot, counted: true }
    }

    fn yield_excess(&mut self, limit: usize) -> bool {
        if self.counted && claim_excess(&ACTIVE_WORKERS, limit) {
            self.counted = false;
            return true;
        }
        false
    }
}

impl Drop for ActiveWorker {
    fn drop(&mut self) {
        if self.counted {
            ACTIVE_WORKERS.fetch_sub(1, Release);
        }
    }
}

fn background_limit(n: usize, pressure: Pressure) -> usize {
    if pressure == Pressure::Calm { n } else { (n / 2).clamp(1, 3) }
}

fn boost_cap(logical: usize, n: usize, pressure: Pressure) -> usize {
    if pressure == Pressure::Calm { n } else {
        (logical / 2).saturating_sub(1).clamp(1, n)
    }
}

fn frame_threads() -> usize {
    static LOGICAL: OnceLock<usize> = OnceLock::new();
    *LOGICAL.get_or_init(crate::host::effective_frame_threads)
}

fn boost_limit(pressure: Pressure, blocked: bool) -> usize {
    if pressure == Pressure::Calm {
        return threads();
    }
    let logical = frame_threads();
    // Reserve one donation for the list the submitter actually sleeps on.
    boost_cap(logical, threads(), pressure) - usize::from(!blocked)
}

fn reserve_boost(count: &AtomicUsize, limit: usize, apply: impl FnOnce() -> bool) -> bool {
    if count.fetch_update(AcqRel, Acquire, |n| (n < limit).then_some(n + 1)).is_err() {
        return false;
    }
    if apply() {
        return true;
    }
    count.fetch_sub(1, AcqRel);
    false
}

fn should_demote(required: bool, waiting: bool) -> bool {
    !required && !waiting
}

fn boost_owner(rec: &Recording, blocked: bool) {
    if priority_mode().peak_priority() == 0 {
        return;
    }
    let packed = rec.owner.load(Acquire);
    if let Some((slot, ep)) = unpack_owner(packed) {
        WORKER_SLOTS[slot].boost_if_epoch(ep, false, blocked);
    }
}

/// HNH (`LARP_HNH_ATTENDUE_RAPIDE`): the calling thread is about to sleep until `pending` are translated, all of
/// them under way: their workers go to the fast cores, if there is room (`crate::hnh_attendue`).
fn preter_aux_attendus(pending: &[Arc<Recording>]) {
    if !crate::hnh_attendue::allume() {
        return;
    }
    // (The others are raised already, where they may be.)
    boost_owner(&pending[0], true);
    let mut pretes = smallvec::SmallVec::<[usize; 8]>::new();
    for rec in pending {
        if let Some((slot, ep)) = unpack_owner(rec.owner.load(Acquire))
            && WORKER_SLOTS[slot].preter(ep)
        {
            pretes.push(slot);
        }
    }
    if pretes.is_empty() {
        return;
    }
    crate::hnh_attendue::laisser_partir(std::time::Instant::now(), || pending[0].done());
    for slot in pretes {
        WORKER_SLOTS[slot].elargir();
    }
}

fn wake_workers(wake_count: usize) {
    if wake_count > 1 {
        WORK.notify_all();
    } else if wake_count == 1 {
        WORK.notify_one();
    }
}

/// Optional per-submission wall times. Worker activity can overlap every
/// interval. This cannot by itself attribute time to the GPU or driver.
fn trace_us() -> u64 {
    static US: OnceLock<u64> = OnceLock::new();
    *US.get_or_init(|| {
        std::env::var("LARP_THIN_TRACE_MS")
            .ok()
            .and_then(|raw| raw.trim().parse::<u64>().ok())
            .unwrap_or(0)
            .saturating_mul(1_000)
    })
}


/// Maximum cached back-lists per host list type (`[0]` direct, `[1]` compute).
/// HNH build: 256, as HNH GPT R3 kept (in all), not VODKA 0.7.6's 48: a list let
/// go takes its D3D12 lists with it, and a burst of lists makes them again on the
/// way. What a finished list held for its commands is given back before
/// (`HostList::release`), so an idle one costs its D3D12 lists alone.
const BACKS_MOST: usize = 256;

/// Lists of ours no recording uses, split by host command list type:
/// `[0]` direct, `[1]` compute (`kind == 2`).
static BACKS: [Mutex<Vec<usize>>; 2] = [Mutex::new(Vec::new()), Mutex::new(Vec::new())];

/// A title list's calls, handed over in chunks, and the list of ours they
/// are made on.
pub(crate) struct Recording {
    c23: crate::c23_chain::Recording,
    kind: u32,
    inner: Mutex<Inner>,
    /// Translated to its end.
    done: AtomicBool,
    /// Marked on close or on active batch promotion. A reset gets a fresh one.
    required: AtomicBool,
    /// Number of threads currently waiting on [`Self::moved`]; avoids calling
    /// `Condvar::notify_all()` on every chunk when no submitter is waiting.
    waiters: std::sync::atomic::AtomicU32,
    /// Mirror of `inner.back` for lock-free reads once created.
    back_ptr: std::sync::atomic::AtomicUsize,
    /// Told when chunks are translated and when it is done.
    moved: Condvar,
    abandoned: AtomicBool,
    /// Chunks handed over, and translated.
    handed: AtomicU64,
    translated: AtomicU64,
    ready_c27_us: AtomicU64,
    /// Command words handed over, and translated (finer-grained LPT estimate).
    handed_words: AtomicU64,
    translated_words: AtomicU64,
    /// Packed `(slot + 1) | (epoch << 8)` of the worker currently translating
    /// this recording (0 when none), for instant priority inheritance.
    owner: AtomicU64,
    morceaux: Morceaux,
}

/// HNH (`LARP_HNH_MORCEAUX`): what the thread that sends wants of a recording before its end, and what it gets.
#[derive(Default)]
struct Morceaux {
    voulu: AtomicBool,
    /// Words translated when it was last cut: the translator's alone.
    coupe: AtomicU64,
    /// Given up by the list of ours: they go to the card from here, or are lost.
    prets: Mutex<Prets>,
}

#[derive(Default)]
struct Prets(Vec<super::Detached>);

// SAFETY: closed host lists, as those of `crate::queue::Ahead`: the thread that recorded them lets go of them here, and
// the one that sends is the only one to touch them from then on.
unsafe impl Send for Prets {}

/// Words translated between two cuts of a recording: less is not worth a submission.
const MOTS_PAR_MORCEAU: u64 = 4 * CHUNK as u64;

impl Morceaux {
    fn prendre(&self) -> Vec<super::Detached> {
        std::mem::take(&mut held(&self.prets).0)
    }
}

#[derive(Default)]
struct Inner {
    trace: Option<Arc<RecordingTrace>>,
    /// Keep translated chunks in front of the pending ones. Commands can
    /// name places in their buffers until CLOSE.
    chunks: Vec<Vec<u64>>,
    finished: usize,
    /// COM objects (`This`) pinned via `AddRef` for the duration of this
    /// recording; released after `CLOSE` finishes translating or on `Drop`.
    refs: Vec<usize>,
    /// It is among [`READY`] or being translated.
    scheduled: bool,
    /// The list of ours (0: none yet).
    back: usize,
    /// External calls need intermediate progress. Submitters only need CLOSE.
    /// Registered and checked under the same lock as the translated count.
    progress: c32_sched::Progress,
    /// True only while a translator owns the removed chunk. Unlike
    /// scheduled, this excludes records still queued or between owners.
    executing: bool,
    /// That list was closed by the stream.
    closed: bool,
}

impl Inner {
    // Only a completed recording can have a reader. Keep its snapshot stable
    // even if a stream unexpectedly has more work after CLOSE.
    fn trace_mut(&mut self) -> Option<&mut RecordingTrace> {
        self.trace.as_mut().map(Arc::make_mut)
    }

    fn needs_wake(&self, closed: bool, waiters: &std::sync::atomic::AtomicU32) -> bool {
        if closed {
            return waiters.load(Acquire) != 0;
        }
        if !self.progress.has_readers() {
            return false;
        }
        // finished equals translated before CLOSE. On any unexpected
        // post-close work the count has reset: use the original wake policy.
        if self.closed || self.progress.due(self.finished as u64) {
            return true;
        }
        c32_sched::SKIPPED_NOTIFY.fetch_add(1, Relaxed);
        false
    }

    /// Only advance these counters under the recording lock. With writers
    /// serialized, a release store publishes the new count to waiters.
    fn advance(&mut self, count: &AtomicU64) {
        self.advance_by(count, 1);
    }

    fn advance_by(&mut self, count: &AtomicU64, delta: u64) {
        count.store(count.load(Relaxed).wrapping_add(delta), Release);
    }

    fn has_pending(&self) -> bool {
        self.finished < self.chunks.len()
    }

    /// The one scheduled translator takes a chunk out while the front can
    /// append more. Moving the Vec leaves the command words at the same address.
    fn next_chunk(&mut self) -> Option<Vec<u64>> {
        let chunk = self.chunks.get_mut(self.finished)?;
        self.executing = true;
        Some(std::mem::take(chunk))
    }

    fn finish_chunk(&mut self, words: Vec<u64>) {
        self.executing = false;
        debug_assert!(self.chunks[self.finished].is_empty());
        self.chunks[self.finished] = words;
        self.finished += 1;
    }

    fn take_finished(&mut self) -> Vec<Vec<u64>> {
        let mut chunks = std::mem::take(&mut self.chunks);
        let finished = std::mem::take(&mut self.finished);
        // CLOSE normally ends the stream. Leave any later chunks queued.
        if finished < chunks.len() {
            self.chunks = chunks.split_off(finished);
        }
        chunks
    }

    fn take_all(&mut self) -> Vec<Vec<u64>> {
        let mut chunks = std::mem::take(&mut self.chunks);
        let finished = std::mem::take(&mut self.finished);
        if finished < chunks.len() {
            // As before, return pending buffers before translated ones. A
            // panicking translator has already dropped its in-flight buffer.
            chunks.rotate_left(finished);
            if chunks[0].is_empty() {
                chunks.remove(0);
            }
        }
        chunks
    }
}

impl Recording {
    fn new(kind: u32) -> Self {
        Recording {
            kind,
            inner: Mutex::new(Inner {
                trace: (trace_us() != 0).then(Arc::<RecordingTrace>::default),
                ..Inner::default()
            }),
            done: AtomicBool::new(false),
            required: AtomicBool::new(false),
            waiters: std::sync::atomic::AtomicU32::new(0),
            back_ptr: std::sync::atomic::AtomicUsize::new(0),
            moved: Condvar::new(),
            abandoned: AtomicBool::new(false),
            handed: AtomicU64::new(0),
            translated: AtomicU64::new(0),
            ready_c27_us: AtomicU64::new(0),
            c23: crate::c23_chain::Recording::new(),
            handed_words: AtomicU64::new(0),
            translated_words: AtomicU64::new(0),
            owner: AtomicU64::new(0),
            morceaux: Morceaux::default(),
        }
    }

    /// HNH ([`Morceaux`]): what was translated into `back` so far, its last `mots` words just now, is cut off for the
    /// thread that sends, which asked. By the thread that translates, between two chunks.
    #[cold]
    fn entamer(&self, back: This, mots: u64) {
        let total = self.translated_words.load(Relaxed) + mots;
        if total.saturating_sub(self.morceaux.coupe.load(Relaxed)) < MOTS_PAR_MORCEAU {
            return;
        }
        let parts = super::morceau(back);
        if parts.is_empty() {
            return;
        }
        self.morceaux.coupe.store(total, Relaxed);
        self.donner(parts);
    }

    /// HNH: `parts`, cut off its list, are the sending thread's. One cut at a time, never two in one submission: the
    /// next list of ours does not know what this one writes, and its fills are done before any list of its submission
    /// runs (`crate::host::plan_card_order`); behind another submission they are ordered.
    fn donner(&self, parts: Vec<super::Detached>) {
        held(&self.morceaux.prets).0.extend(parts);
        self.morceaux.voulu.store(false, Release);
        // Who waits looks at them under this lock before it sleeps: past it, it sleeps, and hears this.
        drop(held(&self.inner));
        self.moved.notify_all();
    }

    /// Remaining untranslated work for LPT (`largest_first`) scheduling:
    /// prefers exact command word count when populated, falling back to chunk count.
    #[inline]
    fn remaining_work(&self) -> u64 {
        let words = self.handed_words.load(Relaxed).saturating_sub(self.translated_words.load(Relaxed));
        if words != 0 {
            words
        } else {
            self.handed.load(Relaxed).saturating_sub(self.translated.load(Relaxed))
        }
    }

    fn done(&self) -> bool {
        self.done.load(Acquire)
    }

    /// The list of ours it went to (null: none yet).
    fn back(&self) -> This {
        let p = self.back_ptr.load(Acquire);
        if p != 0 {
            return p as This;
        }
        held(&self.inner).back as This
    }

    /// Takes it out of [`READY`] if no thread has taken it yet: the caller
    /// translates it ([`Self::run`]).
    fn claim(self: &Arc<Self>) -> bool {
        let mut ready = held(&READY);
        match ready.queue.iter().position(|r| Arc::ptr_eq(r, self)) {
            Some(i) => {
                ready.queue.remove(i);
                true
            }
            None => false,
        }
    }

    /// Waits until the chunks handed over so far are translated (and with
    /// `whole`, until it is done); translates it here if no thread of ours
    /// has taken it.
    fn wait(self: &Arc<Self>, whole: bool) {
        self.wait_impl(whole, c32_enabled(), false);
    }

    /// HNH: [`Self::wait`] for the chunks handed over so far, by a thread that has no part in
    /// this list: translated here, it goes no further than them. The list may still be growing,
    /// under another thread of the title's.
    fn wait_prefix(self: &Arc<Self>) {
        self.wait_impl(false, c32_enabled(), true);
    }

    // Acquire the recording lock opportunistically. A live translator
    // cannot hand its recording to READY while we hold this guard. On
    // contention or an unproved owner, use the normal steal path.
    #[inline]
    fn in_flight(&self) -> Option<std::sync::MutexGuard<'_, Inner>> {
        self.inner.try_lock().ok().filter(|i| i.scheduled && i.executing)
    }

    fn wait_impl(self: &Arc<Self>, whole: bool, sched: bool, prefix_only: bool) {
        let target = self.handed.load(Acquire);
        let prefix = if sched { target } else { 0 };
        loop {
            let finished = if whole { self.done() } else { self.translated.load(Acquire) >= target };
            if finished {
                return;
            }
            let inner = if sched && let Some(inner) = self.in_flight() {
                c32_sched::SKIPPED_CLAIM.fetch_add(1, Relaxed);
                inner
            } else {
                if self.claim() {
                    let _ = self.run_slice(None, prefix_only.then_some(target));
                    continue;
                }
                held(&self.inner)
            };
            let finished = if whole { self.done() } else { self.translated.load(Acquire) >= target };
            if finished {
                return;
            }
            // A claim can race the worker that takes the next chunk.
            self.wait_for_prefix(inner, whole, prefix, std::time::Duration::from_millis(2));
        }
    }

    fn wait_for_change(
        &self,
        inner: std::sync::MutexGuard<'_, Inner>,
        whole: bool,
        timeout: std::time::Duration,
    ) -> bool {
        self.wait_for_prefix(inner, whole, 0, timeout)
    }

    fn wait_for_prefix(
        &self,
        mut inner: std::sync::MutexGuard<'_, Inner>,
        whole: bool,
        prefix: u64,
        timeout: std::time::Duration,
    ) -> bool {
        if !whole {
            inner.progress.start(prefix);
        }
        self.waiters.fetch_add(1, AcqRel);
        // Publish the waiter before donating so the next chunk cannot
        // mistake this for a completed external call and immediately demote.
        boost_owner(self, true);
        let (mut inner, result) = self.moved.wait_timeout(inner, timeout).unwrap_or_else(|e| e.into_inner());
        self.waiters.fetch_sub(1, Release);
        if !whole {
            inner.progress.end();
        }
        !result.timed_out()
    }

    fn run_guarded(self: &Arc<Self>) {
        // An inline caller must finish its work before returning.
        let _ = self.run_slice(None, None);
    }

    fn run_slice(self: &Arc<Self>, active: Option<&mut ActiveWorker>, until: Option<u64>) -> Option<Arc<Self>> {
        std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| self.run_inner(active.is_some(), active, until)))
            .unwrap_or_else(|_| crate::host::fail(format_args!("a thread that translates lists panicked")))
    }

    #[cfg(test)]
    fn run(self: &Arc<Self>, worker: bool) -> Option<Arc<Self>> {
        self.run_inner(worker, None, None)
    }

    /// Translates what there is. Combines recording the previous chunk's
    /// completion with taking the next chunk under a single `self.inner` lock.
    /// `until` (HNH): once that many chunks are translated, the rest goes back among
    /// [`READY`], as [`Front::hand_over_impl`] puts it there.
    fn run_inner(
        self: &Arc<Self>,
        worker: bool,
        mut active: Option<&mut ActiveWorker>,
        until: Option<u64>,
    ) -> Option<Arc<Self>> {
        let slot = active.as_ref().map(|worker| worker.slot);
        let mode = priority_mode();
        let demand_prio = slot.is_some() && mode == PriorityMode::Demand;
        let active_epoch = slot.map(|s| (s, WORKER_SLOTS[s].begin_recording()));
        let _owner_guard = active_epoch.map(|(s, ep)| {
            let token = pack_owner(s, ep);
            self.owner.store(token, Release);
            OwnerGuard {
                owner: &self.owner,
                worker: &WORKER_SLOTS[s],
                token,
            }
        });
        if demand_prio
            && let Some((s, ep)) = active_epoch
            && self.required.load(Acquire)
            && SUBMITTING.load(Acquire) != 0
        {
            WORKER_SLOTS[s].boost_if_epoch(ep, true, false);
        }

        let by_size = largest_first();
        let mut completed = 0usize;
        let mut prev: Option<(Vec<u64>, bool)> = None;
        let mut tracing = false;
        let mut timing = None;
        let mut back: This = std::ptr::null();
        loop {
            let (chunk, wake_done, need_back) = {
                let mut inner = held(&self.inner);
                if let Some((done_chunk, closed)) = prev.take() {
                    if let Some(t) = inner.trace_mut() && let Some(sample) = timing.take() {
                        t.chunk(sample);
                    }
                    let done_words = done_chunk.len() as u64;
                    inner.finish_chunk(done_chunk);
                    inner.advance_by(&self.translated_words, done_words);
                    inner.advance(&self.translated);
                    // Waking a submitter for each chunk makes it rescan a
                    // batch that is still running. handoff() still checks
                    // every waiter, including those waiting for CLOSE.
                    let wake = inner.needs_wake(closed, &self.waiters);
                    if closed {
                        inner.closed = true;
                        let kept = inner.take_finished();
                        let next_chunk = inner.next_chunk();
                        let refs = if next_chunk.is_none() {
                            inner.scheduled = false;
                            std::mem::take(&mut inner.refs)
                        } else {
                            Vec::new()
                        };
                        self.c23.publishing();
                        self.done.store(true, Release);
                        drop(inner);
                        // Completion has already been published. A sleeping
                        // submitter need not wait for recycling or COM cleanup.
                        if wake {
                            self.moved.notify_all();
                        }
                        give_back(kept);
                        if !refs.is_empty() {
                            release_refs(refs);
                        }
                        (next_chunk?, false, false)
                    } else {
                        completed += 1;
                        // (READY busy: one chunk more, and it is tried again.) As in [`handoff`], never a
                        // list a submission waits for, which does not look for it in READY again, nor one
                        // another thread waits for further on.
                        if until.is_some_and(|n| self.translated.load(Acquire) >= n)
                            && inner.has_pending()
                            && let Ok(mut ready) = READY.try_lock()
                            && !self.required.load(Acquire)
                            && self.waiters.load(Acquire) == 0
                        {
                            c27_thin::queued(&self.ready_c27_us);
                            ready.queue.push_back(self.clone());
                            let idle = ready.idle != 0;
                            drop(ready);
                            drop(inner);
                            if idle {
                                WORK.notify_one();
                            }
                            return None;
                        }
                        // When a burst starts mid-recording, return excess
                        // background work at a chunk boundary. Keep scheduled
                        // set and never surrender a recording with a waiter.
                        if let Some(active) = active.as_deref_mut()
                            && !wake && inner.has_pending() && !self.required.load(Acquire)
                            && self.waiters.load(Acquire) == 0 && SUBMITTING.load(Acquire) == 0
                        {
                            let limit = background_limit(threads(), stream_pressure());
                            if ACTIVE_WORKERS.load(Acquire) > limit
                                && let Ok(mut ready) = READY.try_lock()
                                && active.yield_excess(limit)
                            {
                                c27_thin::queued(&self.ready_c27_us);
                                ready.queue.push_back(self.clone());
                                return None;
                            }
                        }
                        if worker
                            && SUBMITTING.load(Acquire) != 0
                            && completed.is_multiple_of(WORKER_QUANTUM)
                            && !self.required.load(Acquire)
                            && inner.has_pending()
                            // A registered prefix reader still pins its owner
                            // even on chunks where no notification is due.
                            && !inner.progress.has_readers()
                            && let Ok(mut ready) = READY.try_lock()
                            && let Some(next) = handoff(&mut ready.queue, self, by_size)
                        {
                            // Exchange one active recording for one queued one.
                            // The number of runnable jobs has not changed.
                            if let Some(t) = inner.trace_mut() {
                                t.queued = Some(std::time::Instant::now());
                                t.handoffs += 1;
                            }
                            return Some(next);
                        }
                        let next_chunk = inner.next_chunk();
                        if next_chunk.is_none() {
                            inner.scheduled = false;
                            drop(inner);
                            if wake {
                                self.moved.notify_all();
                            }
                            return None;
                        }
                        (next_chunk.unwrap(), wake, false)
                    }
                } else {
                    let Some(chunk) = inner.next_chunk() else {
                        inner.scheduled = false;
                        let wake = self.waiters.load(Acquire) != 0;
                        drop(inner);
                        if wake {
                            self.moved.notify_all();
                        }
                        return None;
                    };
                    if let Some(t) = inner.trace_mut() {
                        tracing = true;
                        t.resume(std::time::Instant::now());
                    }
                    let existing_back = inner.back;
                    if existing_back != 0 {
                        back = existing_back as This;
                    }
                    (chunk, false, existing_back == 0)
                }
            };
            if wake_done {
                self.moved.notify_all();
            }
            // Allocate/pop the host back-list off `self.inner` so recording and
            // submitting threads never stall behind `BACKS` or `CreateCommandList`.
            if need_back {
                let b = back_list(self.kind) as usize;
                self.back_ptr.store(b, Release);
                held(&self.inner).back = b;
                back = b as This;
            }
            if mode.peak_priority() > 0 && let Some((s, ep)) = active_epoch {
                let slot = &WORKER_SLOTS[s];
                let required = self.required.load(Acquire);
                let waiting = self.waiters.load(Acquire) != 0;
                if slot.is_boosted() {
                    if demand_prio && should_demote(required, waiting) {
                        slot.ensure_normal();
                    } else {
                        let limit = boost_limit(stream_pressure(), waiting);
                        slot.demote_excess(&BOOSTED_WORKERS, limit, set_thread_priority_os);
                    }
                } else if mode == PriorityMode::AboveNormal || waiting || required && SUBMITTING.load(Acquire) != 0 {
                    slot.boost_if_epoch(ep, true, waiting);
                }
            }
            // (A global table is read under [`reading`], at each draw.)
            let start = tracing.then(trace::Start::now);
            let (calls, closed) = translate(back, &chunk, &self.abandoned);
            if !closed && self.morceaux.voulu.load(Acquire) {
                self.entamer(back, chunk.len() as u64);
            }
            self.c23.translated(calls);
            if let Some(start) = start {
                timing = Some(start.finish(calls, closed, worker));
            }
            prev = Some((chunk, closed));
        }
    }
}

impl Drop for Recording {
    fn drop(&mut self) {
        let inner = self.inner.get_mut().unwrap_or_else(|e| e.into_inner());
        if inner.back != 0 {
            if !inner.closed {
                // Left in the middle.
                super::close(inner.back as This);
            }
            let pool = usize::from(compute_for(self.kind));
            let keep = {
                let mut backs = held(&BACKS[pool]);
                (backs.len() < BACKS_MOST).then(|| backs.push(inner.back)).is_some()
            };
            if !keep {
                // SAFETY: `back_list` made it with `Box::into_raw`; nobody uses it.
                unsafe { drop(Box::from_raw(inner.back as *mut List)) };
            }
        }
        // A partial recording can still refer to its words while close flushes it.
        give_back(inner.take_all());
        let refs = std::mem::take(&mut inner.refs);
        if !refs.is_empty() {
            release_refs(refs);
        }
    }
}

/// A list of ours, closed (opened by its stream's first call, a reset).
/// One kept is taken only if its host list is of the type `kind`'s queue
/// takes ([`compute_for`]).
fn back_list(kind: u32) -> This {
    let compute = compute_for(kind);
    let kept = {
        let mut backs = held(&BACKS[usize::from(compute)]);
        let at = backs.iter().rposition(|&back| {
            // SAFETY: a list of ours nobody uses.
            let list = unsafe { super::recording(back as This) };
            list.host.as_ref().is_some_and(|host| host.compute == compute)
        });
        at.map(|at| backs.swap_remove(at))
    };
    if let Some(back) = kept {
        // SAFETY: a list of ours nobody uses.
        unsafe { (*(back as *mut List)).kind = kind };
        return back as This;
    }
    Box::into_raw(super::back_list_boxed(kind)).cast_const().cast()
}

thread_local! {
    /// This thread is one of ours that translates.
    static TRANSLATOR: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

fn fast_cores_enabled() -> bool {
    static ENABLED: OnceLock<bool> = OnceLock::new();
    *ENABLED.get_or_init(|| {
        matches!(
            std::env::var("LARP_THIN_CORES").ok().as_deref().map(str::trim),
            Some("1" | "fast" | "pcores" | "FAST" | "PCORES")
        )
    })
}

static TOPOLOGY: OnceLock<(usize, usize)> = OnceLock::new();

/// Called by thread placement before the first title list.
pub fn set_stream_topology(physical: usize, background: usize) {
    let _ = TOPOLOGY.set((physical, background));
}

fn threads_for(logical: usize, physical: usize, explicit: Option<usize>) -> usize {
    if let Some(n) = explicit.filter(|&n| n != 0) {
        n.min(MOST_THREADS)
    } else if logical <= 6 || (1..=4).contains(&physical) {
        2
    } else if logical <= 8 {
        3
    } else {
        (logical / 2).min(8)
    }
}

fn threads() -> usize {
    static COUNT: OnceLock<usize> = OnceLock::new();
    *COUNT.get_or_init(|| {
        let explicit = std::env::var("LARP_THIN_THREADS").ok().and_then(|s| s.trim().parse().ok());
        threads_for(crate::host::effective_frame_threads(), TOPOLOGY.get().map_or(0, |t| t.0), explicit)
    })
}

#[cfg(test)]
fn priority_for(asked: Option<&str>) -> i32 {
    PriorityMode::parse(asked).peak_priority()
}

pub(super) fn priority() -> i32 {
    priority_mode().peak_priority()
}

fn start() {
    c30::prime();
    tracing::info!("hnh c32 list roots enabled={}", c32_roots::enabled());
    c30_external::prime();
    c31_finish::prime();
    tracing::info!("hnh c32 sched enabled={}", c32_enabled());
    let n = threads();
    let prio_mode = priority_mode();
    let fast_cores = fast_cores_enabled();
    let by_size = largest_first();
    for i in 0..n {
        let worker = move || {
            TRANSLATOR.set(true);
            c27_thin::registered();
            let slot = i.min(MOST_THREADS - 1);
            SHARD.set(slot);
            if fast_cores {
                crate::host::frame_thread();
            }
            if prio_mode.disable_throttling() {
                crate::host::disable_thread_power_throttling();
            }
            let _registration = (prio_mode.peak_priority() > 0)
                .then(|| WORKER_SLOTS[slot].register_current_thread());
            // HNH (`LARP_HNH_ESSAIS`, `LARP_HNH_LISTES_ECONOMES`): this worker is off the title's cores.
            let mut hnh_aside = false;
            loop {
                let (mut recording, mut active) = {
                    let mut ready = held(&READY);
                    let mut tried_restore = false;
                    loop {
                        let submitting = SUBMITTING.load(Acquire) != 0;
                        let capped = !ready.queue.is_empty() && !submitting
                            && ACTIVE_WORKERS.load(Acquire) >= background_limit(n, stream_pressure());
                        if !capped && let Some(r) = take_ready(&mut ready.queue, submitting, by_size) {
                            // Admissions are serialized by READY. Count calm work too so a
                            // pressure transition sees already-running background slices.
                            break (r, ActiveWorker::admit(slot));
                        }
                        // Only a worker about to park must restore unconditionally.
                        // Recheck READY after the OS call, even if it failed.
                        if !tried_restore && prio_mode.peak_priority() > 0 && WORKER_SLOTS[slot].is_boosted() {
                            drop(ready);
                            WORKER_SLOTS[slot].ensure_normal();
                            tried_restore = true;
                            ready = held(&READY);
                            continue;
                        }
                        ready.idle += 1;
                        ready = if capped {
                            // Hysteresis can expire without another producer event.
                            WORK.wait_timeout(ready, std::time::Duration::from_millis(20))
                                .unwrap_or_else(|e| e.into_inner()).0
                        } else {
                            WORK.wait(ready).unwrap_or_else(|e| e.into_inner())
                        };
                        ready.idle -= 1;
                    }
                };
                let aside = crate::hnh_essais::allume(crate::hnh_essais::Essai::Listes);
                if aside != hnh_aside {
                    hnh_aside = aside;
                    held(&WORKER_SLOTS[slot].ctrl).pret.ecarter(aside);
                    crate::host::background_thread(aside);
                }
                c27_thin::translating(true);
                loop {
                    if prio_mode == PriorityMode::Demand
                        && WORKER_SLOTS[slot].is_boosted()
                        && (!recording.required.load(Acquire) || SUBMITTING.load(Acquire) == 0)
                    {
                        WORKER_SLOTS[slot].ensure_normal();
                    }
                    let suite = crate::hnh_chemin::notre(crate::hnh_chemin::Notre::Traduit, || recording.run_slice(Some(&mut active), None));
                    match suite {
                        Some(next) => recording = next,
                        None => break,
                    }
                }
                c27_thin::translating(false);
            }
        };
        // A draw can make the pipeline it needs on this thread (make_here).
        let thread = crate::pipeline::worker_builder().name(format!("larp-list-{i}"));
        if let Err(e) = thread.spawn(worker) {
            tracing::warn!(error = %e, "deferred lists: a thread less to translate them");
        }
    }
    tracing::info!(
        threads = n,
        early_priority = early_priority(),
        largest_first = by_size,
        hnh_active_batch = hnh_active_batch(),
        priority = prio_mode.label(),
        disable_throttling = prio_mode.disable_throttling(),
        cores = if fast_cores { "fast" } else { "all" },
        "deferred lists: list calls are written down and translated by threads of ours (LARP_DEFER_LISTS=1, or auto: as tried)"
    );
}

/// The front of a title list whose calls are written down.
fn front<'a>(this: This) -> &'a mut Front {
    // SAFETY: only open-list recording methods call this. The title gives
    // one thread exclusive recording access until close. All submission
    // paths (including the priority pass) use locked_front instead.
    unsafe { (*this.cast_mut().cast::<List>()).thin.get_mut() }.unwrap_or_else(|e| e.into_inner())
}

fn locked_front<'a>(this: This) -> MutexGuard<'a, Front> {
    // SAFETY: a live front. Serialize only this list's handoff, and release
    // the guard before waiting for translation or touching another front.
    held(unsafe { &(*this.cast::<List>()).thin })
}

/// Whether `this` is a title list whose calls are written down.
pub(crate) fn is_front(this: This) -> bool {
    if this.is_null() {
        return false;
    }
    // SAFETY: an object whose first field is its function table.
    let table = unsafe { this.cast::<*const ()>().read() };
    table == super::THIN_FUNCTIONS.0.as_ptr().cast() || table == super::NEWER_THIN_FUNCTIONS.0.as_ptr().cast()
}

/// The list of ours to use for `this` now, for a call made outside the
/// stream (a method not written down, an upscaler's or a ray tracing
/// build's recording): what was handed over before is translated first, so
/// the call takes its place in order. `this` itself if it is not a title
/// list written down; null if it has no recording.
#[track_caller]
pub(crate) fn for_external(this: This) -> This {
    if !is_front(this) {
        return this;
    }
    // HNH build (`LARP_HNH_DEUX_ETAGES`, counts): a call not written down
    // waits for the translation so far; counted by the method that called.
    let _external = crate::deuxetages::external(std::panic::Location::caller());
    let recording = {
        let mut front = locked_front(this);
        front.hand_over_impl(c30_external::enabled());
        front.recording.clone()
    };
    let Some(recording) = recording else { return std::ptr::null() };
    recording.wait(false);
    recording.back()
}

/// HNH ([`crate::rt::hnh_derriere`]): the way to a batch of structures written down in a recording.
struct EnRoute(Arc<Recording>);

impl crate::rt::hnh_derriere::EnRoute for EnRoute {
    fn attendre(&self) {
        self.0.wait_prefix();
    }
}

/// HNH ([`crate::rt::hnh_derriere`]): the rest of a build call of the title's, written down in `this` where
/// the call is, and made by the thread that translates it once it gets there. Handed over at once: whoever
/// waits for these structures waits for the chunks handed over ([`Recording::wait`]). With nothing written since
/// the last one, it joins it, unless that thread is past them ([`Groupe`]). Given back when `this` is not
/// written down, or not being recorded.
pub(crate) fn structures(this: This, mut lot: Box<Lot>) -> Result<(), Box<Lot>> {
    if !is_front(this) {
        return Err(lot);
    }
    let mut front = locked_front(this);
    let Some(recording) = front.recording.clone().filter(|_| !front.closed) else { return Err(lot) };
    let route: Arc<dyn crate::rt::hnh_derriere::EnRoute> = Arc::new(EnRoute(recording.clone()));
    lot.inscrire(&route);
    // (only this list's front hands its chunks over, and it is ours)
    if let Some((handed, groupe)) = &front.groupe
        && (front.words.is_empty() || (!lot.haut() && que_des_barrieres(&front.words)))
        && *handed == recording.handed.load(Relaxed)
        && crate::rt::hnh_derriere::groupe::reunis()
    {
        // Its last word written down: nothing is between the two, or what it may go before.
        lot.passer_devant(!front.words.is_empty());
        match groupe.ajouter(lot) {
            Ok(()) => return Ok(()),
            Err(rendu) => lot = rendu,
        }
        lot.passer_devant(false);
    }
    let groupe = Groupe::neuf(lot);
    front.put(STRUCTURES, &[Arc::into_raw(groupe.clone()) as u64]);
    front.hand_over();
    front.groupe = Some((recording.handed.load(Relaxed), groupe));
    Ok(())
}

/// HNH ([`crate::rt::hnh_derriere::tailles::reunies`]): `words` are only barriers and sizes, nothing the card carries
/// out: a batch of structures may be made before them, behind one barrier for all of theirs.
fn que_des_barrieres(words: &[u64]) -> bool {
    crate::rt::hnh_derriere::tailles::reunies()
        && commands(words).all(|(op, _)| matches!(op, BARRIER | BARRIER_GROUPS | TAILLE))
}

/// The list a submission of `this` will name in its place ([`submitted`]):
/// the list of ours of its recording so far (no wait), else `this`.
pub(crate) fn submitted_as(this: This) -> This {
    if !is_front(this) {
        return this;
    }
    match &locked_front(this).recording {
        Some(recording) => recording.back(),
        None => this,
    }
}

fn largest_first() -> bool {
    static ENABLED: OnceLock<bool> = OnceLock::new();
    *ENABLED.get_or_init(|| {
        default_on_flag(std::env::var("LARP_THIN_LARGEST_FIRST").ok().as_deref())
    })
}

// Adapted from Tequila v0.2.0. Only reorder translation work, never the
// submission slots. Cache each key once as workers advance during the sort.
fn promote_pending(
    pending: &mut [Arc<Recording>],
    queue: &Mutex<ReadyQueue>,
    by_size: bool,
    active: bool,
    queue_filter: bool,
) -> (Option<Arc<Recording>>, usize, Option<Submission>) {
    if pending.len() > 1 && (by_size || pending.iter().any(|r| r.kind != 0)) {
        pending.sort_by_cached_key(|r| std::cmp::Reverse(work_key(r, by_size)));
    }
    let mut promoted = smallvec::SmallVec::<[Arc<Recording>; 8]>::new();
    let mut ready = held(queue);
    if ready.queue.is_empty() {
        return (None, 0, None);
    }
    if queue_filter && c29_queue::eligible(ready.queue.len(), pending.len()) {
        let mut scan = c29_queue::Scan::new(&mut ready.queue, pending.len(), true);
        for rec in pending.iter() {
            if !rec.done() && let Some(r) = scan.take(rec) {
                promoted.push(r);
            }
        }
    } else {
        for rec in pending.iter() {
            if !rec.done()
                && let Some(pos) = ready.queue.iter().position(|r| Arc::ptr_eq(r, rec))
                && let Some(r) = ready.queue.remove(pos)
            {
                promoted.push(r);
            }
        }
    }
    // The submitter will take one itself. Only ask workers to yield if
    // another recording actually remains queued. Mark in-flight members
    // as well, so they cannot be displaced by their own siblings. READY
    // stays locked until the whole batch and its marks have been published.
    let active_priority = (active && promoted.len() > 1).then(|| {
        for rec in pending {
            if !rec.done() {
                rec.required.store(true, Release);
            }
        }
        Submission::begin()
    });
    let mut ordered = promoted.into_iter();
    let first = ordered.next();
    let remaining = ordered.len();
    for r in ordered.rev() {
        ready.queue.push_front(r);
    }
    let wake = remaining.min(ready.idle);
    (first, wake, active_priority)
}

/// The lists of ours for the title lists of a submission, in order, each
/// translated to its end (lists not written down as they are).
///
/// Batch-aware submission drain (VODKA Wave 8 + v0.7.3): marks the entire batch
/// `required` upfront so workers immediately preempt background/next-frame lists
/// and inherit `ABOVE_NORMAL` priority on demand, promotes still-queued recordings
/// largest-first to the front of [`READY`], wakes idle workers, and lets the
/// submitting thread steal & translate queued work before waiting on in-flight lists.
///
/// (HNH build, `LARP_HNH_DEUX_ETAGES`, P1: in two halves, [`close`] and
/// [`finish`], the second of which `crate::queue` may run on
/// `larp-submit-ahead`; here one after the other, as before.)
pub(crate) fn submitted(lists: &[This]) -> Vec<This> {
    finish(close_inner(lists, false), false).0
}

/// HNH build (`LARP_HNH_DEUX_ETAGES`, P1): a submission's lists closed and
/// marked on the title's thread ([`close`]), their translation not waited
/// for yet ([`finish`]).
pub(crate) struct Closed {
    t0: std::time::Instant,
    /// How long [`close`] took.
    closed: std::time::Duration,
    lists: usize,
    out: Vec<This>,
    slots: Vec<Option<Arc<Recording>>>,
    pending: c29::Pending,
    priority: Option<Submission>,
}

// SAFETY: what goes to another thread is the recordings (shared with the
// translating threads already) and `out`: placeholders and the title's lists
// not written down, which [`finish`] only gives back as they are, never
// looking into them. (Whoever runs it elsewhere sees to the rest: `crate::queue`
// moves only submissions of lists all written down.)
unsafe impl Send for Closed {}

/// The recordings of a finished submission ([`finish`]): each keeps the list
/// of ours it was translated into, whatever the title does with its own list,
/// until this goes.
pub(crate) struct Kept(#[allow(dead_code)] Vec<Option<Arc<Recording>>>);

/// [`submitted`]'s first half, on the title's thread: closes and marks every
/// list of the batch written down (putting its recording first with
/// `LARP_THIN_EARLY_PRIORITY`). The title may reset its lists once this is
/// done: a recording submitted is not passed over ([`Front::leave`]).
pub(crate) fn close(lists: &[This]) -> Closed {
    // Reuse the C29 slot mask without turning on its independent launcher
    // trial. Kept owns every slot; holes and repeated names stay in order.
    let c29 = c29::enabled();
    let compact = !c29 && lists.len() <= 64 && c32_enabled();
    let batch = close_inner(lists, c29 || compact);
    if compact && let c29::Pending::Deferred(mask) = &batch.pending && *mask != 0 {
        c32_sched::CLOSED_REFS.fetch_add(u64::from(mask.count_ones()), Relaxed);
    }
    batch
}

fn close_inner(lists: &[This], defer: bool) -> Closed {
    // HNH build (`LARP_HNH_DEUX_ETAGES`, counts): the translation wait, its parts in [`finish`].
    let _rest = crate::deuxetages::measure(crate::deuxetages::Kind::ThinRest);
    let t0 = std::time::Instant::now();
    let prioritize = early_priority();
    let mut priority = None;
    let mut out = Vec::with_capacity(lists.len());
    let mut slots: Vec<Option<Arc<Recording>>> = Vec::with_capacity(lists.len());
    let mut pending = c29::Pending::new(defer, lists.len());
    // Pre-mark every incomplete recording in this batch before closing any list
    // so workers waking or hitting a chunk boundary immediately see the full
    // batch (including large recordings near the end of `lists`).
    if prioritize && lists.len() > 1 {
        for &l in lists {
            if is_front(l)
                && let Some(r) = &locked_front(l).recording
                && !r.done()
            {
                priority.get_or_insert_with(Submission::begin);
                r.required.store(true, Release);
            }
        }
    }
    for &l in lists {
        if !is_front(l) {
            out.push(l);
            slots.push(None);
            continue;
        }
        let mut front = locked_front(l);
        // Workers may take work while this loop closes the rest of the batch.
        if prioritize && let Some(r) = &front.recording && !r.done() {
            priority.get_or_insert_with(Submission::begin);
            r.required.store(true, Release);
        }
        front.close();
        front.submitted = true;
        if let Some(recording) = front.recording.clone() {
            if !recording.done() {
                pending.remember(slots.len(), &recording);
            }
            out.push(std::ptr::null());
            slots.push(Some(recording));
        }
    }
    Closed { t0, closed: t0.elapsed(), lists: lists.len(), out, slots, pending, priority }
}

/// [`submitted`]'s second half: waits until the recordings are translated
/// (translating queued ones itself) and gives the lists of ours in the
/// submission's order, with the recordings that keep them ([`Kept`]).
/// `moved`: run on another thread than [`close`], later (`crate::queue`):
/// its times count from here, with the closing, not the time in between.
pub(crate) fn finish(closed: Closed, moved: bool) -> (Vec<This>, Kept) {
    let (lists, kept, _) = finir(closed, moved, None);
    (lists, kept)
}

/// HNH (`LARP_HNH_TETE_EN_AVANCE`): sends the first lists of ours of a submission now, or says why not
/// (`crate::queue::en_avance`).
pub(crate) type Envoyer<'a> = dyn FnMut(Avance<'_>) -> Result<(), Refus> + 'a;

/// HNH (`LARP_HNH_TETE_EN_AVANCE`): [`finish`] on the thread that sends. Rather than sleep for long, it gives
/// `envoyer` the lists the submission starts with, those already translated; with `LARP_HNH_MORCEAUX`, also what is
/// of the one after them. Also how many of the lists given back went so: the first ones, once each; the caller sends
/// the others behind them (of the first of these, what is left).
pub(crate) fn finish_en_avance(closed: Closed, envoyer: &mut Envoyer<'_>) -> (Vec<This>, Kept, usize) {
    finir(closed, true, Some(envoyer))
}

/// HNH: the lists of ours of the recordings `slots` starts with, as far as they are translated, as [`finir`] will
/// give them back.
fn tete_prete(slots: &[Option<Arc<Recording>>]) -> Result<Vec<This>, Refus> {
    let (tete, _) = pretes(slots);
    if tete.is_empty() {
        return Err(Refus::Rien);
    }
    // A list named again only repeats its syncs: both namings stay in one submission.
    if nommee_deux_fois(slots) {
        return Err(Refus::Double);
    }
    Ok(tete)
}

/// HNH: the lists of ours that `slots` starts with, as far as they are translated, and the first recording that is not.
fn pretes(slots: &[Option<Arc<Recording>>]) -> (Vec<This>, Option<&Arc<Recording>>) {
    let mut tete = Vec::new();
    for slot in slots {
        match slot {
            Some(recording) if recording.done() => tete.push(recording.back()),
            attendue => {
                tete.retain(|list| !list.is_null());
                return (tete, attendue.as_ref());
            }
        }
    }
    tete.retain(|list| !list.is_null());
    (tete, None)
}

fn nommee_deux_fois(slots: &[Option<Arc<Recording>>]) -> bool {
    let mut noms: Vec<usize> = slots.iter().flatten().map(|r| Arc::as_ptr(r) as usize).collect();
    noms.sort_unstable();
    noms.windows(2).any(|deux| deux[0] == deux[1])
}

/// HNH (`LARP_HNH_MORCEAUX`): a recording that the submission waits for and that goes to the card part by part; the
/// lists of ours before it that have not gone yet go with its first parts.
struct Entame {
    rec: Arc<Recording>,
    avant: Vec<This>,
}

impl Entame {
    /// Sends the parts it was given, if any; how many whole lists went with them.
    fn envoyer(&mut self, envoyer: &mut Envoyer<'_>) -> Option<usize> {
        let parts = self.rec.morceaux.prendre();
        if parts.is_empty() {
            return None;
        }
        let avant = std::mem::take(&mut self.avant);
        // (Never refused.)
        let _ = envoyer(Avance::Morceaux(&avant, parts));
        Some(avant.len())
    }
}

fn finir(closed: Closed, moved: bool, mut tete: Option<&mut Envoyer<'_>>) -> (Vec<This>, Kept, usize) {
    let _rest = crate::deuxetages::measure(crate::deuxetages::Kind::ThinRest);
    // HNH: the lists sent ahead; of the head, when, and whether the rest was translated by then; else why none was.
    let mut gone = 0;
    let mut parties = None;
    let mut refus = None;
    let mut entame: Option<Entame> = None;
    let Closed { t0, closed, lists, mut out, slots, pending, priority } = closed;
    let thin_t0 = if moved { std::time::Instant::now().checked_sub(closed).unwrap_or(t0) } else { t0 };
    // A lightweight split of a slow batch, without per-command tracing,
    // cycle queries or allocations on the list workers.
    let trace = trace_us();
    let threshold = if trace == 0 && crate::cadence_gpt::trial() && !crate::queue::c21_pacing::enabled() { 20_000 } else { trace };
    let probe1912 = gpt1912::threshold_us();
    let probe27 = moved && c27_thin::enabled() && crate::submitahead::on_worker();
    let timed = threshold != 0 || probe1912 != 0 || probe27;
    let mut batch1912 = gpt1912::Batch::default();
    let by_size = largest_first();
    let demand_boost = priority_mode() == PriorityMode::Demand;
    let mut inline_us = 0u64;
    let mut sleep_us = 0u64;
    let mut inline_lists = 0usize;
    let mut skipped_c27 = 0usize;
    let mut waits = 0usize;
    let closed_us = if timed { closed.as_micros() as u64 } else { 0 };
    let c23_begin = crate::c23_chain::now();
    let c23_detail = c23_begin != 0 && crate::queue::presented().is_multiple_of(32);
    let mut c23_waits = 0u64;
    let (incomplete, mut pending) = pending.resolve(&slots);
    if probe27 {
        c27_thin::pending(incomplete, pending.len(), closed_us);
        if incomplete != 0 { c27_thin::snapshot(); }
    }
    if !pending.is_empty() {
        // Immediately elevate any worker already translating an in-flight
        // recording from this batch so it runs in parallel with our inline work.
        if demand_boost {
            for rec in &pending {
                boost_owner(rec, false);
            }
        }
        let mut run_inline = |rec: Arc<Recording>, first: bool| {
            let chunks = if probe1912 != 0 {
                rec.handed.load(Relaxed).saturating_sub(rec.translated.load(Relaxed))
            } else { 0 };
            let start = timed.then(std::time::Instant::now);
            let _translating = crate::deuxetages::measure(crate::deuxetages::Kind::ThinSelf);
            rec.run_guarded();
            if let Some(start) = start {
                let elapsed = start.elapsed();
                inline_us += elapsed.as_micros() as u64;
                if probe27 {
                    c27_thin::claim(start, first, rec.ready_c27_us.load(Relaxed));
                }
                if probe1912 != 0 {
                    batch1912.record(first, chunks, elapsed.as_nanos() as u64);
                }
                inline_lists += 1;
            }
        };
        let reprise = moved && c30::reprise();
        let event_wait = moved && !timed && c31_finish::enabled();
        let mut retry = c31_finish::Retry::default();
        let bench = moved && (c27_no_rescan() || reprise || event_wait);
        let active = moved && pending.len() > 1 && hnh_active_batch();
        let queue_filter = moved && c29_queue_enabled();
        // Claim the first (largest) queued recording and leave the rest at the
        // front of `READY` for workers, waking any idle workers immediately.
        let (first, wake, mut active_priority) =
            promote_pending(&mut pending, &READY, by_size, active, queue_filter);
        wake_workers(wake);
        // close() has handed over CLOSE for every member. A later enqueue of
        // a closed recording requires handoff(). Our priority guards mean all
        // unfinished members were marked required before READY was unlocked.
        // Without either priority mode, Submission::begin is unreachable.
        // Never deduce this from a transient SUBMITTING count of zero.
        // The opt-in stream yield can requeue a running member as well.
        let sealed = bench && !stream_enabled() && c27_sealed(
            priority.is_some() || active_priority.is_some(),
            early_priority(), hnh_active_batch(),
        );
        // HNH (`LARP_HNH_COUPE=mesure`): what cutting the list waited for would gain.
        let mut coupe = hnh_coupe::Attente::nouvelle();
        // A missing first job means that promotion found no queued member.
        let mut check_ready = !(sealed && first.is_none());
        if let Some(rec) = first {
            run_inline(rec, true);
        }
        // Drain all remaining incomplete recordings: prefer stealing any
        // queued item in this batch over sleeping on an in-flight item.
        loop {
            pending.retain(|r| !r.done());
            if pending.is_empty() {
                break;
            }
            // Never skip a queued sibling. With one in-flight target, keep
            // its mutex through the done check and waiter registration.
            let mut running = None;
            if check_ready {
                if pending.len() == 1 && moved && !timed && c32_enabled() {
                    running = pending[0].in_flight();
                }
                if running.is_some() {
                    c32_sched::SKIPPED_SCAN.fetch_add(1, Relaxed);
                } else {
                    let claimed = {
                        let mut ready = held(&READY);
                        if queue_filter && c29_queue::eligible(ready.queue.len(), pending.len()) {
                            let mut scan = c29_queue::Scan::new(&mut ready.queue, pending.len(), true);
                            pending.iter().find_map(|rec| scan.take(rec))
                        } else {
                            let mut found = None;
                            for rec in &pending {
                                if let Some(pos) = ready.queue.iter().position(|r| Arc::ptr_eq(r, rec)) {
                                    found = ready.queue.remove(pos);
                                    break;
                                }
                            }
                            found
                        }
                    };
                    if let Some(rec) = claimed {
                        run_inline(rec, false);
                        continue;
                    }
                }
                // All remaining recordings are closed and actively running on
                // workers (none can be re-queued while `required` or with
                // `SUBMITTING == 0`); skip re-locking `READY` unless a wait times out.
                check_ready = false;
            } else if sealed {
                skipped_c27 += 1;
            }
            // No queued sibling remains. Stop preemption checks before sleeping.
            drop(active_priority.take());
            // The wait below donates to the owner of a `running` target itself.
            if demand_boost && running.is_none() {
                for rec in &pending {
                    boost_owner(rec, false);
                }
            }
            // HNH (`LARP_HNH_ATTENDUE_RAPIDE`): this thread sleeps next. It looks for a few microseconds before it
            // widens the loan: never with the target's lock, which its worker needs to go on.
            if moved && crate::hnh_attendue::allume() {
                drop(running.take());
                preter_aux_attendus(&pending);
            }
            // HNH (`LARP_HNH_TETE_EN_AVANCE`): rather than sleep for long, the lists this submission starts with
            // go to the card. (Not with the target's lock: its worker needs it to go on.)
            let mut bientot = false;
            if let Some(envoyer) = tete.as_deref_mut() {
                // The parts of a list first: they came off it, and what follows goes behind them.
                if let Some(e) = &mut entame {
                    // (Read before its parts are taken: past its end, or once it gave what was asked of it, no more comes.)
                    let fini = e.rec.done() || !e.rec.morceaux.voulu.load(Acquire);
                    drop(running.take());
                    if let Some(n) = e.envoyer(envoyer) {
                        gone += n;
                        check_ready = true;
                        continue;
                    }
                    if fini {
                        entame = None;
                    }
                }
                if parties.is_none() && gone == 0 && entame.is_none() {
                    let mots = pending.iter().map(|rec| rec.remaining_work()).max().unwrap_or(0);
                    let essai = if hnh_tete::assez_long(mots) {
                        drop(running.take());
                        tete_prete(&slots).and_then(|lists| envoyer(Avance::Tete(&lists)).map(|()| lists.len()))
                    } else {
                        Err(Refus::Court)
                    };
                    match essai {
                        Ok(n) => {
                            gone = n;
                            parties = Some((std::time::Instant::now(), pending.iter().all(|rec| rec.done())));
                            check_ready = true;
                            continue;
                        }
                        Err(pourquoi) => {
                            bientot = pourquoi.passager();
                            refus = Some(pourquoi);
                        }
                    }
                }
                if hnh_tete::morceaux()
                    && entame.is_none()
                    && let (mut avant, Some(rec)) = pretes(&slots)
                    && hnh_tete::assez_long(rec.remaining_work())
                    && !nommee_deux_fois(&slots)
                {
                    drop(running.take());
                    avant.drain(..gone);
                    match envoyer(Avance::Demande(&avant)) {
                        Ok(()) => {
                            rec.morceaux.voulu.store(true, Release);
                            hnh_tete::morceau_demande();
                            entame = Some(Entame { rec: rec.clone(), avant });
                        }
                        Err(pourquoi) => bientot |= pourquoi.passager(),
                    }
                }
            }
            // All remaining recordings are actively running on `larp-list-*`
            // threads; wait on the first (largest) one. HNH: on the one that gives parts, if there is one.
            let target = entame.as_ref().map(|e| &e.rec).filter(|rec| !rec.done()).unwrap_or(&pending[0]);
            let inner = running.unwrap_or_else(|| held(&target.inner));
            if !target.done() && (entame.is_none() || held(&target.morceaux.prets).0.is_empty()) {
                let start = timed.then(std::time::Instant::now);
                let _waiting = crate::deuxetages::measure(crate::deuxetages::Kind::ThinWait);
                let id = Arc::as_ptr(target) as usize;
                if let Some(c) = &mut coupe {
                    c.avant(id, pending.len() == 1, &inner);
                }
                let timeout = if event_wait {
                    retry.timeout(id, || c31_finish::can_park(sealed, pending.len(), || {
                        inner.scheduled && READY.try_lock().is_ok_and(|ready| {
                            !ready.queue.iter().any(|r| Arc::ptr_eq(r, target))
                        })
                    }))
                } else {
                    std::time::Duration::from_millis(5)
                };
                // HNH: what kept the first lists back may pass before the end of this wait: asked again soon.
                let timeout = if bientot {
                    timeout.min(std::time::Duration::from_millis(1))
                } else {
                    timeout
                };
                let c23_enter = crate::c23_chain::now();
                let noted = crate::stall::doing(crate::stall::Doing::ListsWait, pending.len() as u64);
                let allure = tete.is_some().then(|| (target.remaining_work(), std::time::Instant::now()));
                let signalled = target.wait_for_change(inner, true, timeout);
                if let Some((mots, debut)) = allure
                    && target.done()
                {
                    hnh_tete::apprendre(mots, debut.elapsed());
                }
                drop(noted);
                if let Some(c) = &mut coupe {
                    c.apres(target.done());
                }
                if !signalled {
                    // The watchdog looks at READY again, sealed or not.
                    check_ready = true;
                }
                if c23_enter != 0 {
                    let returned = crate::c23_chain::now();
                    c23_waits += 1;
                    target.c23.wait(c23_enter, returned, signalled, target.done(),
                        pending.len(), timeout.as_micros() as u64, c23_waits);
                }
                if event_wait {
                    retry.observed(id, timeout, signalled);
                    if timeout.as_millis() > 1 {
                        c31_finish::wake(target.done(), signalled);
                    }
                }
                if let Some(start) = start {
                    sleep_us += start.elapsed().as_micros() as u64;
                    if probe27 { c27_thin::dependency(start, pending.len(), signalled); }
                    waits += 1;
                }
            }
        }
        // HNH: parts given since the last look go before the rest.
        if let (Some(mut e), Some(envoyer)) = (entame.take(), tete.as_deref_mut()) {
            gone += e.envoyer(envoyer).unwrap_or(0);
        }
        if event_wait && skipped_c27 != 0 {
            c31_finish::skipped(skipped_c27);
        }
        if reprise && skipped_c27 != 0 {
            c30::skipped(skipped_c27);
        }
    }
    drop(priority);
    let last_done = if trace != 0 && thin_t0.elapsed().as_micros() >= u128::from(threshold) {
        trace::last_done(&slots, thin_t0)
    } else {
        None
    };
    // Resolve placeholders in submission order in the original output buffer.
    // Only a missing translated list removes a slot, so written never passes i.
    let mut written = 0;
    for (i, slot) in slots.iter().enumerate() {
        let list = match slot {
            None => out[i],
            Some(recording) => {
                let back = recording.back();
                if let Some(row) = recording.c23.visible(c23_detail) {
                    row.resolve(i, recording.translated.load(Relaxed));
                    for (rank, part) in crate::list::host_parts_of(back).enumerate() {
                        row.part(&part.c23_recording, part.id(), i, rank);
                    }
                }
                if back.is_null() {
                    continue;
                }
                back
            }
        };
        out[written] = list;
        written += 1;
    }
    out.truncate(written);
    crate::c23_chain::batch(t0, closed, c23_begin, slots.len(), incomplete, c23_waits, c23_detail);
    let total_us = thin_t0.elapsed().as_micros() as u64;
    crate::host::note_hitch_us(crate::host::HITCH_THIN_WAIT, total_us);
    if threshold != 0 && total_us >= threshold {
        tracing::info!(
            total_us, closed_us, inline_us, sleep_us, inline_lists, waits, incomplete,
            skipped_c27,
            hnh_active_handoffs_total = HNH_ACTIVE_HANDOFFS.load(Relaxed),
            lists,
            other_us = total_us.saturating_sub(closed_us + inline_us + sleep_us),
            "deferred lists: submission time on the calling thread"
        );
        if let Some(t) = last_done {
            t.report(thin_t0);
        }
    }

    if probe1912 != 0 && total_us >= probe1912 {
        debug_assert_eq!(batch1912.first_n + batch1912.stolen_n, inline_lists as u64);
        tracing::info!(
            "hnh gpt1912 inline total_us={} closed_us={} inline_us={} sleep_us={} waits={} incomplete={} lists={} claims={:?}",
            total_us, closed_us, inline_us, sleep_us, waits, incomplete, lists, batch1912.fields()
        );
    }
    match (parties, refus) {
        (Some((depuis, tard)), _) => hnh_tete::suite(depuis.elapsed(), tard),
        (None, Some(pourquoi)) => hnh_tete::refusee(pourquoi),
        (None, None) => {}
    }
    (out, Kept(slots), gone)
}

/// Before the title rewrites a global block's table (once a frame): while the
/// returned guard lives, each persistent table this thread writes is kept from
/// the draws being translated, from its first write on ([`table_writing`]).
/// The caller lets one rewrite run at a time (the front end's lock): a rewrite
/// takes tables' locks in the order it writes them. (Waiting first for
/// everything handed over to be translated cost the title's threads ~119 ms a
/// frame at a heavy spot.)
pub(crate) fn drain() -> Option<Rewriting> {
    on().then(Rewriting::begin)
}

/// The title's persistent tables: 62 global blocks, two frame halves each. A
/// set of them is a `u128`; more tables would share locks.
const TABLES: usize = 128;

/// Per persistent table, a lock per translating thread (and one for the
/// others), each on its own cache line: a draw being translated reads a table
/// under its thread's ([`reading`]); a rewrite takes them all. With one lock
/// for all tables every draw stayed out of any rewrite: in a trace of a heavy
/// spot, seven or eight of eight translating threads stood at it a quarter of
/// the time a submission waited for them. A draw holds one table's lock at a
/// time and waits for no other, so a rewrite may take them in any order.
#[repr(align(64))]
struct Shard(std::sync::RwLock<()>);
const SHARDS: usize = MOST_THREADS + 1;
static LOCKS: [[Shard; SHARDS]; TABLES] = [const { [const { Shard(std::sync::RwLock::new(())) }; SHARDS] }; TABLES];

/// The locks a table has in use: one for each translating thread and one for
/// the others.
fn lanes() -> usize {
    static LANES: OnceLock<usize> = OnceLock::new();
    *LANES.get_or_init(|| threads().min(MOST_THREADS) + 1)
}

thread_local! {
    /// This thread's lock of each table.
    static SHARD: std::cell::Cell<usize> = const { std::cell::Cell::new(MOST_THREADS) };
    /// A rewrite is under way on this thread (what it hands over then goes to
    /// threads of ours, whatever [`adapt`] says), the tables it has locked,
    /// and their locks.
    static REWRITING: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    #[cfg(windows)]
    static REWRITE_PREV_PRIO: std::cell::Cell<Option<i32>> = const { std::cell::Cell::new(None) };
    static LOCKED: std::cell::Cell<u128> = const { std::cell::Cell::new(0) };
    static HELD: std::cell::RefCell<Vec<std::sync::RwLockWriteGuard<'static, ()>>> =
        const { std::cell::RefCell::new(Vec::new()) };
}

/// A rewrite of a global table under way on this thread (not `Send`: the locks
/// it takes are the thread's).
pub(crate) struct Rewriting(std::marker::PhantomData<*const ()>);

impl Rewriting {
    fn begin() -> Self {
        REWRITING.set(true);
        Rewriting(std::marker::PhantomData)
    }
}

impl Drop for Rewriting {
    fn drop(&mut self) {
        REWRITING.set(false);
        LOCKED.set(0);
        HELD.with_borrow_mut(Vec::clear);
        #[cfg(windows)]
        if let Some(previous) = REWRITE_PREV_PRIO.take() {
            set_rewrite_priority(previous);
        }
    }
}

#[cfg(windows)]
fn set_rewrite_priority(level: i32) -> bool {
    use windows_sys::Win32::System::Threading::{GetCurrentThread, SetThreadPriority};
    #[cfg(test)]
    HELD.with_borrow(|held| assert!(held.is_empty(), "priority changed while holding table locks"));
    // SAFETY: the rewrite and its non-Send guard run on this same thread.
    unsafe { SetThreadPriority(GetCurrentThread(), level) != 0 }
}

#[cfg(windows)]
fn elevate_writer() {
    use windows_sys::Win32::System::Threading::{GetCurrentThread, GetThreadPriority, THREAD_PRIORITY_ABOVE_NORMAL};
    // SAFETY: synchronous query on this thread. The error sentinel is i32::MAX.
    let before = unsafe { GetThreadPriority(GetCurrentThread()) };
    if before < THREAD_PRIORITY_ABOVE_NORMAL && set_rewrite_priority(THREAD_PRIORITY_ABOVE_NORMAL) {
        REWRITE_PREV_PRIO.set(Some(before));
    }
}

/// Whether this thread is rewriting a global table.
pub(crate) fn rewriting() -> bool {
    REWRITING.get()
}

/// Persistent table `i` is about to be written on this thread: in a rewrite,
/// no draw reads it until the rewrite ends.
pub(crate) fn table_writing(i: u32) {
    if i as usize >= TABLES {
        // Tables past the locks' count share them (more waiting, no lock missed): said once.
        static SAID: std::sync::Once = std::sync::Once::new();
        SAID.call_once(|| tracing::info!(table = i, locks = TABLES, "deferred lists: a table past the lock count; it shares a lock"));
    }
    let table = i as usize % TABLES;
    if !REWRITING.get() || LOCKED.get() >> table & 1 != 0 {
        return;
    }
    #[cfg(windows)]
    if LOCKED.get() == 0 && priority_mode().peak_priority() > 0 {
        elevate_writer();
    }
    HELD.with_borrow_mut(|held| {
        let shards = &LOCKS[table][..lanes()];
        // Grow before taking the first lane so allocation never stalls
        // readers behind a partially acquired table.
        held.reserve(shards.len());
        held.extend(shards.iter().map(|s| s.0.write().unwrap_or_else(|e| e.into_inner())));
    });
    LOCKED.set(LOCKED.get() | 1 << table);
}

/// Protect a draw's snapshot of table `i` and its write count. Descriptor
/// construction can proceed from those words after releasing this guard.
pub(crate) fn reading(i: u32) -> Option<std::sync::RwLockReadGuard<'static, ()>> {
    if !on() {
        return None;
    }
    let lane = SHARD.get().min(lanes() - 1);
    Some(LOCKS[i as usize % TABLES][lane].0.read().unwrap_or_else(|e| e.into_inner()))
}

// ---------------------------------------------------------------------------
// The words of a call.

/// An argument as a word.
trait Word: Copy {
    fn word(self) -> u64;
    fn unword(w: u64) -> Self;
    /// Retain any COM object pointer carried by this argument.
    #[inline]
    fn retain(self, _front: &mut Front) {}
}
macro_rules! words {
    ($($t:ty),*) => { $(impl Word for $t {
        #[inline]
        fn word(self) -> u64 { self as u64 }
        #[inline]
        fn unword(w: u64) -> Self { w as $t }
    })* };
}
words!(u8, u32, i32, u64);
impl Word for This {
    #[inline]
    fn word(self) -> u64 {
        self as u64
    }
    #[inline]
    fn unword(w: u64) -> Self {
        w as This
    }
    #[inline]
    fn retain(self, front: &mut Front) {
        front.retain(self);
    }
}
impl Word for f32 {
    #[inline]
    fn word(self) -> u64 {
        u64::from(self.to_bits())
    }
    #[inline]
    fn unword(w: u64) -> Self {
        f32::from_bits(w as u32)
    }
}

/// The methods whose arguments are all plain values: the one the title
/// calls, and the call made of it later.
macro_rules! plain {
    ($($op:ident $name:ident = $was:path, ($($a:ident: $t:ty),*);)*) => {
        #[allow(clippy::upper_case_acronyms, non_camel_case_types)]
        #[repr(u64)]
        enum Plain { $($op),* , END }
        $(extern "system" fn $name(this: This $(, $a: $t)*) {
            let f = front(this);
            $(Word::retain($a, f);)*
            f.put(Plain::$op as u64, &[$(Word::word($a)),*]);
        })*
        /// Whether `op` was one of them; made on `list`.
        #[inline]
        fn run_plain(op: u64, list: This, w: &[u64]) -> bool {
            match op {
                $(n if n == Plain::$op as u64 => {
                    let mut words = w.iter();
                    $(let $a: $t = Word::unword(words.next().copied().unwrap_or(0));)*
                    let _ = words;
                    let _ = $was(list $(, $a)*);
                })*
                _ => return false,
            }
            true
        }
    };
}

extern "system" fn set_pipeline(this: This, pipeline: This) {
    // The title owns the pointer through the call. Record the original
    // command, with the original references, before any optional hint.
    record_pipeline196(this, pipeline);
    let f=front(this);
    if !f.closed && f.recording.is_some() {
        crate::pipeline::hint196(pipeline);
    }
}

extern "system" fn copy_buffer_region(this: This, dst: This, dst_offset: u64, src: This, src_offset: u64, len: u64) {
    if len != 8 || !taille_ecrite(this, dst, dst_offset, src, src_offset) {
        record_copy_buffer(this, dst, dst_offset, src, src_offset, len);
    }
}

/// HNH ([`crate::rt::hnh_derriere::tailles`]): writes down the title's copy of a compacted size with the size it finds
/// now, on the title's thread: its slot may be a later build call's once this is translated. False: a copy like any
/// other, not written down here.
fn taille_ecrite(this: This, dst: This, dst_offset: u64, src: This, src_offset: u64) -> bool {
    if !crate::rt::hnh_derriere::tailles::recopies_suivies() {
        return false;
    }
    let f = front(this);
    if f.closed || f.recording.is_none() {
        return false;
    }
    let Some(taille) = super::buffer_range(src, src_offset, 8).and_then(|from| crate::rt::taille_de(from as usize)) else {
        return false;
    };
    let Some(to) = super::buffer_range(dst, dst_offset, 8) else { return false };
    f.retain(dst);
    f.retain(src);
    crate::rt::hnh_derriere::tailles::recopiee();
    f.put(TAILLE, &[to as u64, Box::into_raw(Box::new(Taille { a_garder: taille })) as u64]);
    true
}

/// HNH: a [`TAILLE`]'s size: what keeps it, and its address.
struct Taille {
    a_garder: (crate::rt::Garde, usize),
}

plain! {
    TOPOLOGY topology = state::topology, (v: u32);
    STENCIL_REF stencil_ref = state::stencil_ref, (v: u32);
    DEPTH_BOUNDS depth_bounds = state::depth_bounds, (min: f32, max: f32);
    QUAD_MASK quad_mask = state::quad_mask, (mask: u64);
    COMPUTE_CONSTANT compute_constant = state::compute_constant, (slot: u32, value: u32, offset: u32);
    GRAPHICS_CONSTANT graphics_constant = state::graphics_constant, (slot: u32, value: u32, offset: u32);
    COMPUTE_VIEW compute_view = state::compute_view, (slot: u32, address: u64);
    GRAPHICS_VIEW graphics_view = state::graphics_view, (slot: u32, address: u64);
    SET_PIPELINE record_pipeline196 = super::set_pipeline, (pipeline: This);
    DRAW draw = state::draw, (vertices: u32, instances: u32, first: u32, first_instance: u32);
    DRAW_INDEXED draw_indexed = state::draw_indexed, (indices: u32, instances: u32, first: u32, base: i32, first_instance: u32);
    DISPATCH dispatch = state::dispatch, (x: u32, y: u32, z: u32);
    DISPATCH_X dispatch_x = super::dispatch_x, (x: u32, y: u32, z: u32, flags: u32);
    DISPATCH_MESH dispatch_mesh = state::dispatch_mesh, (x: u32, y: u32, z: u32);
    DISPATCH_MESH_X dispatch_mesh_x = state::dispatch_mesh_x, (x: u32, flags: u64, indirect: u64, payload: u64);
    COPY_BUFFER record_copy_buffer = super::copy_buffer_region, (dst: This, dst_offset: u64, src: This, src_offset: u64, len: u64);
    COPY_RESOURCE copy_resource = super::copy_resource, (dst: This, src: This);
    COPY_RESOURCE_X copy_resource_x = super::copy_resource_x, (dst: This, src: This, flags: u32);
    COPY_MEMORY copy_memory = super::copy_memory, (dst: u64, src: u64, len: u64, flags: u32);
    RESOLVE resolve = super::resolve, (dst: This, dst_sub: u32, src: This, src_sub: u32, format: u32);
    BEGIN_QUERY begin_query = super::begin_query, (heap: This, kind: u32, index: u32);
    END_QUERY end_query = super::end_query, (heap: This, kind: u32, index: u32);
    RESOLVE_QUERIES resolve_queries = super::resolve_queries, (heap: This, kind: u32, first: u32, count: u32, buffer: This, offset: u64);
    SHADING_RATE shading_rate_words = state::shading_rate_words, (rate: u32, first: u32, second: u32);
    EXECUTE_INDIRECT execute_indirect = super::execute_indirect, (signature: This, max: u32, arguments: This, offset: u64, count: This, count_offset: u64);
    WRITE32 write32 = super::write32, (address: u64, value: u32, flush: u32, flags: u32);
    WRITE64 write64 = super::write64, (address: u64, value: u64, flush: u32, flags: u32);
    WAIT_VALUE wait_value = super::wait_value, (address: u64, comparison: u32, reference: u32, mask: u32, flags: u32);
    WAIT_VALUE64 wait_value64 = super::wait_value64, (address: u64, comparison: u32, reference: u64, flags: u32);
    SYNC_CACHE sync_cache = super::sync_cache, (flags: u32, control: u32, address: u64, size: u64);
    SYNC_WAIT sync_wait = super::sync_wait, (flags: u32, control: u32, address: u64, size: u64);
}

const fn after(n: u64) -> u64 {
    Plain::END as u64 + n
}
const RESET: u64 = after(0);
const CLOSE: u64 = after(1);
const UPLOAD: u64 = after(2);
const BARRIER: u64 = after(3);
const BARRIER_GROUPS: u64 = after(4);
const VIEWPORTS: u64 = after(5);
const SCISSORS: u64 = after(6);
const BLEND_FACTOR: u64 = after(7);
const HEAPS: u64 = after(8);
const COMPUTE_CONSTANTS: u64 = after(9);
const GRAPHICS_CONSTANTS: u64 = after(10);
const INDEX_BUFFER: u64 = after(11);
const VERTEX_BUFFERS: u64 = after(12);
const TARGETS: u64 = after(13);
const CLEAR_RTV: u64 = after(14);
const CLEAR_DSV: u64 = after(15);
const COPY_TEXTURE: u64 = after(16);
const TABLE: u64 = after(17);
const ROOT_VIEW: u64 = after(18);
// after(19) .. after(21): UAV clears and discards, recorded where the list has them (not in this line:
// its list table leaves those methods unimplemented, so they are not written down).
/// HNH: a header with its one word, the title's phase that wrote the chunk
/// ([`crate::cardzones::hnh_etapes`]). First in a chunk or not there; not one of
/// the title's calls.
const PHASE: u64 = after(22) | 1 << 16;
/// HNH: the rest of ray tracing build calls ([`structures`]); one word, their group ([`Groupe`]), ours until
/// the list of ours takes it.
const STRUCTURES: u64 = after(23);
/// HNH: the title's copy of a compacted size ([`taille_ecrite`]): where to, and the [`Taille`], ours until the
/// list of ours takes it.
const TAILLE: u64 = after(24);

/// The bytes of `count` things at `items` (none if null).
fn bytes_of<'a, T>(items: *const T, count: usize) -> &'a [u8] {
    if items.is_null() || count == 0 {
        return &[];
    }
    // SAFETY: the title passes `count` items.
    unsafe { std::slice::from_raw_parts(items.cast(), count * size_of::<T>()) }
}

/// Where the things are in a stream (null for none).
fn at<T>(w: &[u64], from: usize, count: usize) -> *const T {
    if count == 0 || from >= w.len() { std::ptr::null() } else { w[from..].as_ptr().cast() }
}

/// [`at`] where an empty array is not null.
fn at_or<T>(w: &[u64], from: usize) -> *const T {
    // SAFETY: at most one past the end.
    unsafe { w.as_ptr().add(from.min(w.len())).cast() }
}

/// A render target or depth view's record: as large as `RtvRecord` (the
/// title's view slots are 128 bytes apart).
const RECORD: usize = size_of::<crate::descriptor::RtvRecord>().div_ceil(8);
fn record(handle: u64) -> [u64; RECORD] {
    let mut words = [0u64; RECORD];
    if handle != 0 {
        // SAFETY: a view slot the title passes (larger than a record).
        unsafe {
            std::ptr::copy_nonoverlapping(
                handle as *const u8,
                words.as_mut_ptr().cast(),
                size_of::<crate::descriptor::RtvRecord>(),
            )
        };
    }
    words
}

// ---------------------------------------------------------------------------
// The methods that write their calls down.

extern "system" fn list_close(this: This) -> HRESULT {
    locked_front(this).close();
    S_OK
}
extern "system" fn list_reset(this: This, allocator: This, pipeline: This) -> HRESULT {
    if allocator.is_null() {
        return E_INVALIDARG;
    }
    // SAFETY: the title passes one of our lists.
    let kind = unsafe { (*this.cast::<List>()).kind };
    locked_front(this).begin(kind, pipeline);
    S_OK
}
extern "system" fn list_reset_x(this: This, allocator: This, pipeline: This, _flags: u32) -> HRESULT {
    list_reset(this, allocator, pipeline)
}

/// A block handed out by [`allocate_upload`]: ours until the list of ours
/// takes it (its stream's `UPLOAD`).
struct Upload {
    block: Vec<u8>,
    place: u64,
    size: u64,
    #[cfg(test)]
    _lifetime: Option<Arc<()>>,
}

/// As [`super::allocate_upload`]: the block is made now (the title writes
/// it at once); the list of ours keeps it and its state is told its range
/// in order.
extern "system" fn allocate_upload(this: This, size: u32, alignment: u32) -> *mut u8 {
    let (size, align) = (u64::from(size), (alignment as usize).max(16));
    let Some(len) = usize::try_from(size).ok().and_then(|s| s.checked_add(align)) else {
        return std::ptr::null_mut();
    };
    if this.is_null() || !align.is_power_of_two() {
        return std::ptr::null_mut();
    }
    let mut f = locked_front(this);
    let mut block = vec![0u8; len];
    let start = block.as_mut_ptr();
    // SAFETY: the offset is below `align`, so `size` bytes fit after it.
    let place = unsafe { start.add(start.align_offset(align)) };
    if f.closed || f.recording.is_none() {
        // Not null: without the deferral a block is handed out whatever the
        // list's state, and the title reads through what it is given.
        f.unrecorded.push(block);
        return place;
    }
    // (Moving the vector keeps its heap block where it is.)
    let upload = Box::new(Upload {
        block,
        place: place as u64,
        size,
        #[cfg(test)]
        _lifetime: None,
    });
    f.put(UPLOAD, &[Box::into_raw(upload) as u64]);
    place
}

extern "system" fn barrier(this: This, count: u32, barriers: *const Barrier) -> u32 {
    if !barriers.is_null() {
        let f = front(this);
        // SAFETY: the title passes `count` barriers.
        let slice = unsafe { std::slice::from_raw_parts(barriers, count as usize) };
        for b in slice {
            f.retain(b.first);
            if b.kind == 1 {
                f.retain(b.second as This);
            }
        }
        f.put_with(BARRIER, &[u64::from(count)], &[bytes_of(barriers, count as usize)]);
    }
    0
}

/// `D3D12_BARRIER_GROUP` as the title builds it (`crate::barriers`): its
/// records' size by kind (global, texture, buffer).
#[repr(C)]
#[derive(Clone, Copy)]
struct Group {
    kind: u32,
    count: u32,
    records: *const u8,
}
const _: () = assert!(size_of::<Group>() == 16);
fn group_record_size(kind: u32) -> Option<usize> {
    match kind {
        0 => Some(16),
        1 => Some(64),
        2 => Some(40),
        _ => None,
    }
}
/// The most groups and records a call has (as `crate::barriers` reads them).
const MOST_GROUPS: u32 = 256;
const MOST_RECORDS: u32 = 1024;

/// The groups and their records copied: `(count, carried)`, then per group
/// its kind and count, then the records. Not carried (a group of a kind
/// unknown, too many): null groups, which `crate::barriers` takes as a full
/// barrier.
extern "system" fn barrier_groups(this: This, count: u32, groups: *const u8) {
    let carried = !groups.is_null() && count > 0 && count <= MOST_GROUPS && {
        // SAFETY: the title passes `count` groups.
        let gs = unsafe { std::slice::from_raw_parts(groups.cast::<Group>(), count as usize) };
        gs.iter().all(|g| {
            group_record_size(g.kind).is_some() && (g.count == 0 || (!g.records.is_null() && g.count <= MOST_RECORDS))
        })
    };
    if !carried {
        front(this).put(BARRIER_GROUPS, &[u64::from(count), 0]);
        return;
    }
    // SAFETY: as above.
    let gs = unsafe { std::slice::from_raw_parts(groups.cast::<Group>(), count as usize) };
    record_groups(front(this), gs, packed_lists_193());
}

const INLINE_GROUPS: usize = 8;

// Called only after validating the groups. Pin the resources in the same order
// on both paths, including all duplicates handled by Front::retain.
fn pin_group<'a>(f: &mut Front, g: &'a Group) -> &'a [u8] {
    let size = group_record_size(g.kind).unwrap_or(0);
    let bytes = bytes_of(g.records, size * g.count as usize);
    // Retain every `ID3D12Resource*` referenced by texture (offset 24, stride 64)
    // or buffer (offset 16, stride 40) barrier records.
    let res_off = match g.kind {
        1 => Some(24usize),
        2 => Some(16usize),
        _ => None,
    };
    if let Some(off) = res_off
        && size >= off + size_of::<usize>()
    {
        for rec in bytes.chunks_exact(size) {
            let raw = usize::from_ne_bytes(rec[off..off + size_of::<usize>()].try_into().unwrap());
            f.retain(raw as This);
        }
    }
    bytes
}

fn record_groups(f: &mut Front, gs: &[Group], packed: bool) {
    let count = gs.len();
    if packed && count <= INLINE_GROUPS {
        let mut args = [0u64; 2 + INLINE_GROUPS];
        let mut blobs: [&[u8]; INLINE_GROUPS] = [&[]; INLINE_GROUPS];
        args[0] = count as u64;
        args[1] = 1;
        for (i, g) in gs.iter().enumerate() {
            args[2 + i] = u64::from(g.kind) | u64::from(g.count) << 32;
            blobs[i] = pin_group(f, g);
        }
        f.put_payload(BARRIER_GROUPS, &args[..2 + count], &blobs[..count], packed);
        return;
    }
    let mut args: smallvec::SmallVec<[u64; 10]> = smallvec::SmallVec::with_capacity(2 + count);
    args.push(count as u64);
    args.push(1);
    let mut blobs: smallvec::SmallVec<[&[u8]; 8]> = smallvec::SmallVec::with_capacity(count);
    for g in gs {
        args.push(u64::from(g.kind) | u64::from(g.count) << 32);
        blobs.push(pin_group(f, g));
    }
    f.put_payload(BARRIER_GROUPS, &args, &blobs, packed);
}

// The records refer to the immutable stream, never to temporary argument
// storage. Like the previous Vec, the inline array lives through the call.
fn with_decoded_groups(w: &[u64], n: usize, packed: bool, use_groups: impl FnOnce(&[Group])) {
    let mut from = 2 + n;
    let decoded = (0..n).map(|k| {
        let head = w[2 + k];
        let (kind, count) = (head as u32, (head >> 32) as u32);
        let bytes = group_record_size(kind).unwrap_or(0) * count as usize;
        let records = at(w, from, bytes);
        from += bytes.div_ceil(8);
        Group { kind, count, records }
    });
    if packed && n <= INLINE_GROUPS {
        let mut groups = [Group { kind: 0, count: 0, records: std::ptr::null() }; INLINE_GROUPS];
        for (slot, group) in groups.iter_mut().zip(decoded) {
            *slot = group;
        }
        use_groups(&groups[..n]);
    } else {
        let groups: smallvec::SmallVec<[Group; 8]> = decoded.collect();
        use_groups(&groups);
    }
}

/// HNH build: the combiners are read at the call, the title's memory being its
/// own again once it returns.
extern "system" fn shading_rate(this: This, rate: u32, combiners: *const [u32; 2]) {
    // SAFETY: the title passes two combiners or null.
    let [first, second] = unsafe { combiners.as_ref() }.copied().unwrap_or_default();
    shading_rate_words(this, rate, first, second);
}
extern "system" fn viewports(this: This, count: u32, items: *const D3D12_VIEWPORT) {
    let count = if items.is_null() { 0 } else { count };
    front(this).put_with(VIEWPORTS, &[u64::from(count)], &[bytes_of(items, count as usize)]);
}
extern "system" fn scissors(this: This, count: u32, items: *const RECT) {
    let count = if items.is_null() { 0 } else { count };
    front(this).put_with(SCISSORS, &[u64::from(count)], &[bytes_of(items, count as usize)]);
}
extern "system" fn blend_factor(this: This, factor: *const [f32; 4]) {
    let given = !factor.is_null();
    front(this).put_with(BLEND_FACTOR, &[u64::from(given)], &[bytes_of(factor, usize::from(given))]);
}
extern "system" fn heaps(this: This, count: u32, items: *const This) {
    let count = if items.is_null() { 0 } else { count };
    let f = front(this);
    if count > 0 {
        // SAFETY: the title passes `count` descriptor heap pointers.
        for &heap in unsafe { std::slice::from_raw_parts(items, count as usize) } {
            f.retain(heap);
        }
    }
    f.put_with(HEAPS, &[u64::from(count)], &[bytes_of(items, count as usize)]);
}
fn constants(this: This, op: u64, slot: u32, count: u32, values: *const u32, offset: u32) {
    let count = if values.is_null() { 0 } else { count };
    front(this).put_with(
        op,
        &[u64::from(slot) | u64::from(offset) << 32, u64::from(count)],
        &[bytes_of(values, count as usize)],
    );
}
extern "system" fn compute_constants(this: This, slot: u32, count: u32, values: *const u32, offset: u32) {
    constants(this, COMPUTE_CONSTANTS, slot, count, values, offset);
}
extern "system" fn graphics_constants(this: This, slot: u32, count: u32, values: *const u32, offset: u32) {
    constants(this, GRAPHICS_CONSTANTS, slot, count, values, offset);
}

/// A table bound: with the layout of the fill this thread made just before
/// (`crate::tablefill::noted`, taken now: it is this thread's).
fn bind_table(this: This, compute: bool, slot: u32, handle: u64) {
    let noted = crate::tablefill::noted(handle);
    front(this).put(
        TABLE,
        &[u64::from(compute) | u64::from(noted.is_some()) << 1 | u64::from(slot) << 32, handle, noted.unwrap_or(0)],
    );
}
extern "system" fn compute_table(this: This, slot: u32, handle: u64) {
    bind_table(this, true, slot, handle);
}
extern "system" fn graphics_table(this: This, slot: u32, handle: u64) {
    bind_table(this, false, slot, handle);
}

/// A root shader resource or unordered access view: with the size the
/// engine's setter stored on this thread (`crate::rootsize`, taken now).
fn root_view(this: This, compute: bool, uav: bool, slot: u32, address: u64) {
    let size = state::root_size(compute, uav, slot, address);
    front(this).put(ROOT_VIEW, &[u64::from(compute) | u64::from(slot) << 32, address, size]);
}
extern "system" fn compute_srv(this: This, slot: u32, address: u64) {
    root_view(this, true, false, slot, address);
}
extern "system" fn graphics_srv(this: This, slot: u32, address: u64) {
    root_view(this, false, false, slot, address);
}
extern "system" fn compute_uav(this: This, slot: u32, address: u64) {
    root_view(this, true, true, slot, address);
}
extern "system" fn graphics_uav(this: This, slot: u32, address: u64) {
    root_view(this, false, true, slot, address);
}

extern "system" fn index_buffer(this: This, view: *const IndexView) {
    let given = !view.is_null();
    front(this).put_with(INDEX_BUFFER, &[u64::from(given)], &[bytes_of(view, usize::from(given))]);
}
extern "system" fn vertex_buffers(this: This, start: u32, count: u32, views: *const VertexView) {
    let given = !views.is_null();
    front(this).put_with(
        VERTEX_BUFFERS,
        &[u64::from(start) | u64::from(count) << 32, u64::from(given)],
        &[bytes_of(views, if given { count as usize } else { 0 })],
    );
}
extern "system" fn targets(this: This, count: u32, handles: *const u64, one_range: i32, depth: *const u64) {
    let count = if handles.is_null() { 0 } else { (count as usize).min(8) };
    // SAFETY: the title passes a handle or null.
    let depth = unsafe { depth.as_ref() }.copied().unwrap_or(0);
    let mut records = [0u64; RECORD * 9];
    let mut present = 0u64;
    for i in 0..count {
        // SAFETY: the title passes `count` handles, or the first of a range
        // of views 128 bytes apart.
        let handle = unsafe { if one_range != 0 { *handles + 128 * i as u64 } else { *handles.add(i) } };
        present |= u64::from(handle != 0) << i;
        records[i * RECORD..(i + 1) * RECORD].copy_from_slice(&record(handle));
    }
    records[count * RECORD..(count + 1) * RECORD].copy_from_slice(&record(depth));
    let records = &records[..(count + 1) * RECORD];
    front(this).put_with(
        TARGETS,
        &[count as u64, present, u64::from(depth != 0)],
        &[bytes_of(records.as_ptr(), records.len())],
    );
}
extern "system" fn clear_rtv(this: This, handle: u64, color: *const [f32; 4], count: u32, rects: *const Rect) {
    if handle == 0 || color.is_null() {
        return;
    }
    let count = if rects.is_null() { 0 } else { count };
    let view = record(handle);
    front(this).put_with(
        CLEAR_RTV,
        &[u64::from(count)],
        &[bytes_of(view.as_ptr(), RECORD), bytes_of(color, 1), bytes_of(rects, count as usize)],
    );
}
extern "system" fn clear_dsv(
    this: This,
    handle: u64,
    flags: u32,
    depth: f32,
    stencil: u8,
    count: u32,
    rects: *const Rect,
) {
    if handle == 0 {
        return;
    }
    let count = if rects.is_null() { 0 } else { count };
    let view = record(handle);
    front(this).put_with(
        CLEAR_DSV,
        &[u64::from(count), u64::from(flags) | u64::from(stencil) << 32, Word::word(depth)],
        &[bytes_of(view.as_ptr(), RECORD), bytes_of(rects, count as usize)],
    );
}
extern "system" fn copy_texture_region(
    this: This,
    dst: *const CopyLocation,
    x: u32,
    y: u32,
    z: u32,
    src: *const CopyLocation,
    source_box: *const [u32; 6],
) {
    if dst.is_null() || src.is_null() {
        return;
    }
    let f = front(this);
    // SAFETY: checked non-null; the title passes copy locations.
    unsafe {
        f.retain((*dst).resource);
        f.retain((*src).resource);
    }
    let boxed = !source_box.is_null();
    f.put_with(
        COPY_TEXTURE,
        &[u64::from(x) | u64::from(y) << 32, u64::from(z) | u64::from(boxed) << 32],
        &[bytes_of(dst, 1), bytes_of(src, 1), bytes_of(source_box, usize::from(boxed))],
    );
}
#[allow(clippy::too_many_arguments)] // the method's own arguments
extern "system" fn copy_texture_region_x(
    this: This,
    dst: *const CopyLocation,
    x: u32,
    y: u32,
    z: u32,
    src: *const CopyLocation,
    source_box: *const [u32; 6],
    _flags: u32,
) {
    copy_texture_region(this, dst, x, y, z, src, source_box);
}

// ---------------------------------------------------------------------------
// The calls made of the words.

/// Both translation and abandonment must skip complete payloads, including
/// inline data that happens to look like an upload command.
#[inline]
fn commands(mut stream: &[u64]) -> impl Iterator<Item = (u64, &[u64])> {
    std::iter::from_fn(move || next_command(&mut stream))
}

#[inline]
fn next_command<'a>(stream: &mut &'a [u64]) -> Option<(u64, &'a [u64])> {
    let (&header, rest) = stream.split_first()?;
    let (args, next) = rest.split_at(((header >> 16) as usize).min(rest.len()));
    *stream = next;
    Some((header & 0xffff, args))
}

#[inline(always)]
fn word(w: &[u64], i: usize) -> u64 {
    w.get(i).copied().unwrap_or(0)
}

/// Typed slice of `count` values packed into `w[from..]` (alignment <= 8).
#[inline]
fn at_slice<T>(w: &[u64], from: usize, count: usize) -> &[T] {
    debug_assert!(align_of::<T>() <= align_of::<u64>());
    if count == 0 || from >= w.len() {
        return &[];
    }
    let avail_bytes = (w.len() - from) * size_of::<u64>();
    let Some(need_bytes) = count.checked_mul(size_of::<T>()) else {
        return &[];
    };
    if need_bytes > avail_bytes {
        return &[];
    }
    // SAFETY: `w[from..]` is 8-byte aligned and holds at least `need_bytes` bytes.
    unsafe { std::slice::from_raw_parts(w[from..].as_ptr().cast::<T>(), count) }
}

/// Makes the calls of a stream on `list`: how many, and whether the last
/// one closed it. A recording let go of passes its calls over (all but
/// its reset and close, and the upload blocks it took).
fn translate(list: This, mut stream: &[u64], abandoned: &AtomicBool) -> (u64, bool) {
    let (mut calls, mut closed) = (0u64, false);
    let phase = match stream {
        [PHASE, phase, rest @ ..] => {
            stream = rest;
            Some(*phase)
        }
        _ => None,
    };
    crate::cardzones::hnh_etapes::traduite(phase);
    // HNH (`LARP_HNH_DESSINS_ETAPE`): what this piece asks for.
    let compte = crate::hnh_passes::commencer();
    let mut counts = ChunkCounts::default();
    // Without a list (tests) the calls are only counted: nothing is borrowed.
    let mut skip = list.is_null() || abandoned.load(Acquire);
    let batch = c30::enabled();
    let compact = !batch && c31_constants::enabled();
    let roots = c32_roots::enabled();
    let mut coalesced = 0u64;
    let mut saved = 0u64;
    // Helper re-borrows `back` freshly per opcode so cold `super::*` calls
    // (such as `RESET`, `WAIT_*`, `WRITE*`, `CLOSE`) never alias an active recording borrow.
    let back_mut = || -> &mut Recorded {
        // SAFETY: `list` is always a non-thin back `List` owned exclusively by this translator.
        unsafe { super::recording(list) }
    };
    // HNH: what its binds read, asked of the cache ahead (`LARP_HNH_AVANCE`).
    let avance = if skip { None } else { crate::draw::hnh_avance::paquet() };
    if let Some(a) = &avance {
        back_mut().state.hnh_avance(a.marche, stream);
    }
    while let Some((op, w)) = next_command(&mut stream) {
        calls += 1;
        if calls % 64 == 0 {
            skip = list.is_null() || abandoned.load(Acquire);
        }
        if op == UPLOAD {
            // SAFETY: made by `allocate_upload`, named once.
            let Upload { block, place, size, .. } = *unsafe { Box::from_raw(w[0] as *mut Upload) };
            let back = back_mut();
            back.uploads.push(block);
            if back.host.is_some() && !skip {
                back.state.upload_block(place, size);
            }
            continue;
        }
        if op == STRUCTURES {
            // SAFETY: made by [`structures`], named once. In a list nobody submits its structures are let go
            // of, and no longer under way.
            let groupe = unsafe { Arc::from_raw(w[0] as *const Groupe) };
            groupe.derriere(list as usize, || list.is_null() || abandoned.load(Acquire));
            continue;
        }
        if op == TAILLE {
            // SAFETY: made by [`taille_ecrite`], named once.
            let taille = unsafe { Box::from_raw(w[1] as *mut Taille) };
            if !skip && let Some(host) = super::recording_host(list) {
                crate::rt::taille_donnee(host, w[0] as usize, taille.a_garder);
            }
            continue;
        }
        if skip && op != CLOSE && op != RESET {
            continue;
        }
        if roots && calls % 64 != 63 && c32_roots::pair(op, stream)
            && let Some(first) = c32_roots::decode(op, w)
        {
            // Keep each setter. Commit additional inline commands only under
            // this list's exclusive borrow and before the next abandonment poll.
            super::with_back_state(back_mut(), |_, state| {
                let extra = first.visit(&mut stream, calls, state);
                calls += extra;
                saved += extra;
            });
            continue;
        }
        if compact && (op == Plain::COMPUTE_CONSTANT as u64 || op == Plain::GRAPHICS_CONSTANT as u64) {
            let extra = c31_constants::combine(op, w, &mut stream, calls, |cs, slot, values, start| {
                let mut applied = false;
                super::with_back_state(back_mut(), |_, state| {
                    state.set_constants(cs, slot, values, start);
                    applied = true;
                });
                applied
            });
            if extra != 0 {
                calls += extra;
                coalesced += extra;
                continue;
            }
        }
        if batch && let Some(pair) = c30::pair(op, w, stream, calls) {
            // Only dispatch consecutive root state updates on this recording.
            // Without a host, with_back_state ignores the first call as usual.
            // The cursor advances only when the callback actually ran.
            super::with_back_state(back_mut(), |_, state| {
                let extra = pair.visit(&mut stream, |op| op.apply(state));
                calls += extra;
                saved += extra;
            });
            continue;
        }
        let n = w.first().map_or(0, |&n| n as usize);
        match op {
            op if op == Plain::SET_PIPELINE as u64 => {
                let _zone = larp_tracy::zone_fine!("list: set pipeline");
                let pipeline = word(w, 0) as This;
                if avance.is_some() {
                    // (The recording holds a reference to it.)
                    back_mut().state.hnh_pipeline(pipeline);
                }
                crate::pipeline::bound(pipeline);
                super::with_back_state(back_mut(), |_, s| s.set_pipeline(pipeline));
            }
            TABLE => {
                let _zone = larp_tracy::zone_fine!("list: table");
                let (compute, noted, slot) = (w[0] & 1 != 0, w[0] & 2 != 0, (w[0] >> 32) as u32);
                let (handle, layout) = (w[1], noted.then_some(w[2]));
                super::with_back_state(back_mut(), |_, s| s.set_table_noted(compute, slot, handle, layout));
            }
            ROOT_VIEW => {
                let _zone = larp_tracy::zone_fine!("list: root view");
                let (compute, slot) = (w[0] & 1 != 0, (w[0] >> 32) as u32);
                let (address, size) = (w[1], w[2]);
                super::with_back_state(back_mut(), |_, s| s.set_view(compute, slot, address, size));
            }
            op if op == Plain::GRAPHICS_VIEW as u64 => {
                let _zone = larp_tracy::zone_fine!("list: root view");
                let (slot, address) = (word(w, 0) as u32, word(w, 1));
                #[cfg(feature = "diagnostics")]
                crate::writers::view(false, slot, address, false);
                super::with_back_state(back_mut(), |_, s| s.set_view(false, slot, address, 0));
            }
            op if op == Plain::COMPUTE_VIEW as u64 => {
                let _zone = larp_tracy::zone_fine!("list: root view");
                let (slot, address) = (word(w, 0) as u32, word(w, 1));
                #[cfg(feature = "diagnostics")]
                crate::writers::view(true, slot, address, false);
                super::with_back_state(back_mut(), |_, s| s.set_view(true, slot, address, 0));
            }
            op if op == Plain::GRAPHICS_CONSTANT as u64 => {
                let (slot, value, offset) = (word(w, 0) as u32, word(w, 1) as u32, word(w, 2) as u32);
                super::with_back_state(back_mut(), |_, s| s.set_constants(false, slot, &[value], offset));
            }
            op if op == Plain::COMPUTE_CONSTANT as u64 => {
                let (slot, value, offset) = (word(w, 0) as u32, word(w, 1) as u32, word(w, 2) as u32);
                super::with_back_state(back_mut(), |_, s| s.set_constants(true, slot, &[value], offset));
            }
            GRAPHICS_CONSTANTS => {
                let _zone = larp_tracy::zone_fine!("list: constants");
                let (slot, offset, count) = (w[0] as u32, (w[0] >> 32) as u32, w[1] as usize);
                let values = at_slice::<u32>(w, 2, count);
                super::with_back_state(back_mut(), |_, s| s.set_constants(false, slot, values, offset));
            }
            COMPUTE_CONSTANTS => {
                let _zone = larp_tracy::zone_fine!("list: constants");
                let (slot, offset, count) = (w[0] as u32, (w[0] >> 32) as u32, w[1] as usize);
                let values = at_slice::<u32>(w, 2, count);
                super::with_back_state(back_mut(), |_, s| s.set_constants(true, slot, values, offset));
            }
            op if op == Plain::DRAW_INDEXED as u64 => {
                let _zone = larp_tracy::zone_fine!("list: draw");
                counts.draws += 1;
                let (indices, instances, first, base, first_instance) = (
                    word(w, 0) as u32,
                    word(w, 1) as u32,
                    word(w, 2) as u32,
                    word(w, 3) as i32,
                    word(w, 4) as u32,
                );
                super::with_back_state(back_mut(), |host, s| {
                    s.draw_indexed(host, indices, instances, first, base, first_instance)
                });
            }
            op if op == Plain::DRAW as u64 => {
                let _zone = larp_tracy::zone_fine!("list: draw");
                counts.draws += 1;
                let (vertices, instances, first, first_instance) = (
                    word(w, 0) as u32,
                    word(w, 1) as u32,
                    word(w, 2) as u32,
                    word(w, 3) as u32,
                );
                super::with_back_state(back_mut(), |host, s| {
                    s.draw(host, vertices, instances, first, first_instance)
                });
            }
            op if op == Plain::DISPATCH as u64 => {
                let _zone = larp_tracy::zone_fine!("list: dispatch");
                counts.dispatches += 1;
                let (x, y, z) = (word(w, 0) as u32, word(w, 1) as u32, word(w, 2) as u32);
                super::with_back_state(back_mut(), |host, s| s.dispatch(host, x, y, z, false));
            }
            op if op == Plain::DISPATCH_X as u64 => {
                let _zone = larp_tracy::zone_fine!("list: dispatch");
                counts.dispatches += 1;
                let (x, y, z, flags) = (
                    word(w, 0) as u32,
                    word(w, 1) as u32,
                    word(w, 2) as u32,
                    word(w, 3) as u32,
                );
                #[cfg(feature = "diagnostics")]
                super::note_dispatch_x_flags(flags);
                let threads = flags & super::USE_THREAD_DIMENSIONS != 0;
                super::with_back_state(back_mut(), |host, s| s.dispatch(host, x, y, z, threads));
            }
            op if op == Plain::DISPATCH_MESH as u64 => {
                let _zone = larp_tracy::zone_fine!("list: mesh dispatch");
                counts.draws += 1;
                let (x, y, z) = (word(w, 0) as u32, word(w, 1) as u32, word(w, 2) as u32);
                if y * z != 1 {
                    static ONCE: std::sync::Once = std::sync::Once::new();
                    ONCE.call_once(|| {
                        tracing::warn!(x, y, z, "mesh dispatches: one with y or z groups; only x is run (said once)")
                    });
                }
                super::with_back_state(back_mut(), |host, s| s.dispatch_mesh(host, x));
            }
            op if op == Plain::DISPATCH_MESH_X as u64 => {
                let _zone = larp_tracy::zone_fine!("list: mesh dispatch");
                counts.draws += 1;
                let (x, indirect) = (word(w, 0) as u32, word(w, 2));
                if indirect != 0 {
                    static ONCE: std::sync::Once = std::sync::Once::new();
                    ONCE.call_once(|| tracing::warn!("mesh dispatches: an indirect one dropped (said once)"));
                } else {
                    super::with_back_state(back_mut(), |host, s| s.dispatch_mesh(host, x));
                }
            }
            op if op == Plain::EXECUTE_INDIRECT as u64 => {
                counts.draws += 1;
                super::execute_indirect_back(
                    back_mut(),
                    word(w, 0) as This,
                    word(w, 1) as u32,
                    word(w, 2) as This,
                    word(w, 3),
                    word(w, 4) as This,
                    word(w, 5),
                );
            }
            VERTEX_BUFFERS => {
                let _zone = larp_tracy::zone_fine!("list: vertex buffers");
                let (start, count) = (w[0] as u32, (w[0] >> 32) as u32);
                if w[1] == 0 {
                    super::with_back_state(back_mut(), |_, s| s.clear_vertex_buffers(start, count));
                } else {
                    let views = at_slice::<VertexView>(w, 2, count as usize);
                    super::with_back_state(back_mut(), |_, s| s.set_vertex_buffers(start, views));
                }
            }
            INDEX_BUFFER => {
                let _zone = larp_tracy::zone_fine!("list: index buffer");
                let view = at_slice::<IndexView>(w, 1, n).first();
                super::with_back_state(back_mut(), |_, s| s.set_index_buffer(view));
            }
            op if op == Plain::TOPOLOGY as u64 => {
                let topology = word(w, 0) as u32;
                super::with_back_state(back_mut(), |host, s| s.set_topology(host, topology));
            }
            VIEWPORTS => {
                let items = at_slice::<D3D12_VIEWPORT>(w, 1, n);
                super::with_back_state(back_mut(), |host, s| s.set_viewports(host, items));
            }
            SCISSORS => {
                let items = at_slice::<RECT>(w, 1, n);
                super::with_back_state(back_mut(), |host, s| s.set_scissors(host, items));
            }
            op if op == Plain::STENCIL_REF as u64 => {
                let reference = word(w, 0) as u32;
                super::with_back_state(back_mut(), |host, s| s.set_stencil_ref(host, reference));
            }
            BLEND_FACTOR => {
                let factor = at_slice::<[f32; 4]>(w, 1, n).first();
                super::with_back_state(back_mut(), |host, s| s.set_blend_factor(host, factor));
            }
            op if op == Plain::DEPTH_BOUNDS as u64 => {
                let (min, max) = (f32::unword(word(w, 0)), f32::unword(word(w, 1)));
                super::with_back_state(back_mut(), |host, s| s.set_depth_bounds(host, min, max));
            }
            op if op == Plain::QUAD_MASK as u64 => {
                let mask = word(w, 0);
                super::with_back_state(back_mut(), |_, s| s.set_quad_mask(mask));
            }
            HEAPS => {
                let items = at_slice::<This>(w, 1, n);
                super::with_back_state(back_mut(), |_, s| s.set_heaps(items));
            }
            TARGETS => {
                let _zone = larp_tracy::zone_fine!("list: targets");
                let count = n.min(8);
                let mut handles = [0u64; 8];
                let place = |k: usize| w[3 + k * RECORD..].as_ptr() as u64;
                for (k, h) in handles.iter_mut().enumerate().take(count) {
                    if w[1] >> k & 1 != 0 {
                        *h = place(k);
                    }
                }
                let depth = if w[2] != 0 { place(count) } else { 0 };
                super::with_back_state(back_mut(), |host, s| s.set_targets(host, &handles[..count], depth));
            }
            RESET => {
                // (Only whether there is an allocator is looked at.)
                let allocator: This = std::ptr::NonNull::<u64>::dangling().as_ptr().cast_const().cast();
                super::reset(list, allocator, w[0] as This);
            }
            CLOSE => {
                super::close(list);
                closed = true;
            }
            BARRIER => {
                super::barrier(list, n as u32, at_or(w, 1));
            }
            BARRIER_GROUPS => {
                let carried = w.get(1) == Some(&1);
                if !carried {
                    super::barrier_groups(list, n as u32, std::ptr::null());
                    continue;
                }
                with_decoded_groups(w, n, packed_lists_193(), |groups| {
                    super::barrier_groups(list, n as u32, groups.as_ptr().cast());
                });
            }
            CLEAR_RTV => {
                super::clear_rtv(list, w[1..].as_ptr() as u64, at_or(w, 1 + RECORD), n as u32, at(w, 1 + RECORD + 2, n));
            }
            CLEAR_DSV => {
                super::clear_dsv(
                    list,
                    w[3..].as_ptr() as u64,
                    w[1] as u32,
                    Word::unword(w[2]),
                    (w[1] >> 32) as u8,
                    n as u32,
                    at(w, 3 + RECORD, n),
                );
            }
            COPY_TEXTURE => {
                let step = size_of::<CopyLocation>().div_ceil(8);
                let boxed = (w[1] >> 32) as usize;
                super::copy_texture_region(
                    list,
                    at_or(w, 2),
                    w[0] as u32,
                    (w[0] >> 32) as u32,
                    w[1] as u32,
                    at_or(w, 2 + step),
                    at(w, 2 + 2 * step, boxed),
                );
            }
            _ => {
                let _ = run_plain(op, list, w);
            }
        }
    }
    if let Some(a) = avance {
        a.fini(counts.draws + counts.dispatches);
    }
    if coalesced != 0 {
        c31_constants::record(coalesced);
    }
    if saved != 0 {
        if roots {
            c32_roots::record(saved);
        } else {
            c30::saved(saved);
        }
    }
    if phase.is_some() {
        crate::cardzones::hnh_etapes::traduite(None);
    }
    crate::hnh_passes::finir(compte, phase, calls);
    crate::tablefill::add(crate::tablefill::N::Parts, 1);
    crate::tablefill::add(crate::tablefill::N::Commands, calls);
    (calls, closed)
}

/// The table of a list whose calls are written down: that of the others
/// with the methods that record replaced (slots as in [`super::METHODS`]).
pub(super) const fn table(newer: bool) -> [*const (); 160] {
    let mut f = super::list_table(newer);
    let mut i = 0;
    while i < MINE.len() {
        let (slot, method) = MINE[i];
        f[if newer { newer_slot(slot) } else { slot }] = method;
        i += 1;
    }
    if newer {
        f[142] = quad_mask as *const ();
        f[146] = barrier_groups as *const ();
        f[148] = allocate_upload as *const ();
    }
    f
}

const MINE: [(usize, *const ()); 56] = [
    (9, list_close as *const ()),
    (10, list_reset as *const ()),
    (12, draw as *const ()),
    (13, draw_indexed as *const ()),
    (14, dispatch as *const ()),
    (15, copy_buffer_region as *const ()),
    (16, copy_texture_region as *const ()),
    (17, copy_resource as *const ()),
    (19, resolve as *const ()),
    (20, topology as *const ()),
    (21, viewports as *const ()),
    (22, scissors as *const ()),
    (23, blend_factor as *const ()),
    (24, stencil_ref as *const ()),
    (25, set_pipeline as *const ()),
    (26, barrier as *const ()),
    (28, begin_query as *const ()),
    (29, end_query as *const ()),
    (30, resolve_queries as *const ()),
    (32, heaps as *const ()),
    (35, compute_table as *const ()),
    (36, graphics_table as *const ()),
    (37, compute_constant as *const ()),
    (38, graphics_constant as *const ()),
    (39, compute_constants as *const ()),
    (40, graphics_constants as *const ()),
    (41, compute_view as *const ()),
    (42, graphics_view as *const ()),
    (43, compute_srv as *const ()),
    (44, graphics_srv as *const ()),
    (45, compute_uav as *const ()),
    (46, graphics_uav as *const ()),
    (47, index_buffer as *const ()),
    (48, vertex_buffers as *const ()),
    (50, targets as *const ()),
    (51, clear_dsv as *const ()),
    (52, clear_rtv as *const ()),
    (59, execute_indirect as *const ()),
    (60, copy_memory as *const ()),
    (68, depth_bounds as *const ()),
    (69, write32 as *const ()),
    (70, write64 as *const ()),
    (71, wait_value as *const ()),
    (72, wait_value64 as *const ()),
    (78, dispatch_x as *const ()),
    (83, copy_texture_region_x as *const ()),
    (84, copy_resource_x as *const ()),
    (98, dispatch_mesh_x as *const ()),
    (124, shading_rate as *const ()),
    (127, dispatch_mesh as *const ()),
    (129, sync_cache as *const ()),
    (130, sync_wait as *const ()),
    (137, list_reset_x as *const ()),
    // (Kept as they are, written here so the table says so: they do not
    // touch the list.)
    (33, super::ignored_state as *const ()),
    (34, super::ignored_state as *const ()),
    (73, super::ignored_state as *const ()),
];

#[cfg(test)]
mod scheduler_tests {
    use super::*;

    #[test]
    fn normal_unthrottled_changes_only_priority() {
        assert!(!PriorityMode::Normal.disable_throttling());
        assert!(PriorityMode::Demand.disable_throttling());
        for asked in ["normal-unthrottled", " NORMAL-UNTHROTTLED "] {
            let mode = PriorityMode::parse(Some(asked));
            assert_eq!(mode, PriorityMode::NormalUnthrottled);
            assert_eq!(mode.peak_priority(), 0);
            assert!(mode.disable_throttling());
            assert_eq!(mode.label(), "normal-unthrottled");
        }
    }

    #[test]
    fn translator_priority_preserves_the_existing_normal_overrides() {
        for asked in [None, Some("fast"), Some("Normal"), Some(""), Some("demand"), Some("auto")] {
            assert_eq!(priority_for(asked), 1);
            assert_eq!(PriorityMode::parse(asked), PriorityMode::Demand);
        }
        for asked in ["normal", "NORMAL", " normal ", "0", "off", "OFF"] {
            assert_eq!(priority_for(Some(asked)), 0);
            assert_eq!(PriorityMode::parse(Some(asked)), PriorityMode::Normal);
        }
        for asked in ["1", "on", "true", "above", "above_normal", "always", " ABOVE "] {
            assert_eq!(priority_for(Some(asked)), 1);
            assert_eq!(PriorityMode::parse(Some(asked)), PriorityMode::AboveNormal);
        }
    }

    #[test]
    fn early_priority_and_largest_first_default_on_with_opt_out() {
        for asked in [None, Some(""), Some("1"), Some("on"), Some("true"), Some("yes")] {
            assert!(default_on_flag(asked));
        }
        for asked in ["0", "off", "OFF", "false", "FALSE", "no", " NO "] {
            assert!(!default_on_flag(Some(asked)));
        }
    }

    fn job(required: bool) -> Arc<Recording> {
        let r = Arc::new(Recording::new(0));
        r.required.store(required, Release);
        r
    }

    #[test]
    fn submitted_keeps_direct_and_duplicate_slots_after_a_missing_back() {
        let direct = super::upload_tests::closed_list();
        let direct_ptr: This = (&raw const *direct).cast();
        let back = super::upload_tests::closed_list();
        let back_ptr: This = (&raw const *back).cast();
        let finished = |ptr: This| {
            let mut list = super::upload_tests::closed_list();
            list.object = Object::new(&THIN_FUNCTIONS);
            let recording = job(false);
            // The fixture owns the list. Publish only the completed pointer,
            // keeping it out of the recording's recycling pool.
            recording.back_ptr.store(ptr as usize, Release);
            recording.done.store(true, Release);
            list.thin.get_mut().unwrap().recording = Some(recording);
            list
        };
        let mut missing = finished(std::ptr::null());
        let mut translated = finished(back_ptr);
        let gap: This = (&raw mut *missing).cast_const().cast();
        let front: This = (&raw mut *translated).cast_const().cast();
        assert_eq!(
            submitted(&[gap, direct_ptr, front, gap, std::ptr::null(), front]),
            [direct_ptr, back_ptr, std::ptr::null(), back_ptr]
        );
        assert!(submitted(&[gap]).is_empty());
    }

    #[test]
    fn c29_queue_same_promotion_and_priority_with_live_recordings() {
        let run = |filter, by_size, active| {
            let jobs: Vec<_> = (0..48).map(|i| {
                let rec = job(false);
                rec.handed.store((i * 3) % 7 + 1, Release);
                rec
            }).collect();
            let queue = Mutex::new(ReadyQueue { queue: jobs[..32].iter().cloned().collect(), idle: 0 });
            let mut pending = [33usize, 34, 41, 22, 43, 7, 40, 4, 3, 35, 38, 42, 22, 39, 23, 1]
                .map(|i| jobs[i].clone());
            let (first, _, guard) = promote_pending(&mut pending, &queue, by_size, active, filter);
            let id = |rec: &Arc<Recording>| jobs.iter().position(|v| Arc::ptr_eq(v, rec)).unwrap();
            let order = held(&queue).queue.iter().map(id).collect::<Vec<_>>();
            let required = jobs.iter().map(|r| r.required.load(Acquire)).collect::<Vec<_>>();
            assert_eq!(guard.is_some(), active);
            assert_eq!(order.len(), 31);
            (id(&first.unwrap()), order, required)
        };
        for by_size in [true, false] {
            for active in [true, false] {
                assert_eq!(run(false, by_size, active), run(true, by_size, active));
            }
        }
    }

    #[test]
    fn frame_pool_sizing_honours_physical_cores_and_overrides() {
        for (logical, physical, expected) in [(6, 6, 2), (8, 4, 2), (8, 8, 3), (12, 6, 6),
            (16, 8, 8), (24, 12, 8)]
        {
            assert_eq!(threads_for(logical, physical, None), expected);
            assert_eq!(threads_for(logical, physical, Some(7)), 7);
        }
        assert!(can_shed(12, 6, 0));
        assert!(!can_shed(16, 8, 0));
        assert!(!can_shed(12, 6, 2));
        assert!(!can_shed(12, 6, 4));
    }

    #[test]
    fn pressure_ages_without_new_reads_and_steps_down_only_after_quiet_intervals() {
        use Pressure::*;
        let bus = StreamPressure::default();
        let sample = |now| bus.sample(now, true, true);
        assert_eq!(sample(0), Calm);
        bus.publish(1, 10, false);
        assert_eq!(sample(21), Calm);
        assert_eq!(sample(22), Active);
        assert_eq!(sample(50), Critical);
        bus.publish(0, 0, false);
        assert_eq!(sample(51), Critical);
        assert_eq!(sample(250), Critical);
        bus.publish(4, 250, false);
        assert_eq!(sample(250), Critical);
        bus.publish(0, 0, false);
        assert_eq!(sample(251), Critical);
        assert_eq!(sample(450), Critical);
        assert_eq!(sample(451), Active);
        assert_eq!(sample(600), Active);
        assert_eq!(sample(601), Calm);
        bus.publish(1, 700, true);
        assert_eq!(sample(700), Calm);
        assert_eq!(sample(711), Calm);
        assert_eq!(sample(712), Active);
        assert_eq!(sample(715), Critical);
        assert_eq!(bus.sample(716, false, true), Calm);
    }

    #[test]
    fn active_pressure_can_expire_under_light_continuous_streaming() {
        use Pressure::*;
        let bus = StreamPressure::default();
        bus.publish(4, 0, false);
        assert_eq!(bus.sample(0, true, true), Active);
        bus.detiles.store(3, Release);
        for now in 1..=151 {
            bus.publish(1, now, true);
            assert_eq!(bus.sample(now, true, true), if now < 151 { Active } else { Calm });
        }
        bus.publish(16, 0, true);
        bus.detiles.store(24, Release);
        assert_eq!(bus.sample(200, false, true), Calm);
        assert_eq!(bus.state.load(Acquire), 0);
    }

    #[test]
    fn read_publication_and_urgent_reader_boost_share_the_stream_switch() {
        for asked in [None, Some(""), Some("0"), Some("off"), Some("false"), Some("no")] {
            assert!(!opt_in_flag(asked));
        }
        for asked in ["1", "on", "ON", "true", "TRUE", "yes", " YES "] {
            assert!(opt_in_flag(Some(asked)));
        }
        let enabled = opt_in_flag(std::env::var("LARP_THIN_STREAM_YIELD").ok().as_deref());
        assert_eq!(update_dstorage_pressure(16, Some(std::time::Instant::now()), true), enabled);
        let bus = stream();
        assert_eq!(bus.reads.load(Acquire) != 0, enabled);
        if !enabled {
            assert_eq!(stream_pressure(), Pressure::Calm);
        }
        update_dstorage_pressure(0, None, false);
    }

    #[test]
    fn detile_markers_balance_on_another_thread_without_sharing_test_pressure() {
        let bus = stream();
        let markers: Vec<_> = (0..8).map(|_| DetileQueued::new()).collect();
        assert_eq!(bus.detiles.load(Acquire), if stream_enabled() { 8 } else { 0 });
        std::thread::spawn(move || {
            assert_eq!(stream().detiles.load(Acquire), 0);
            drop(markers);
            assert_eq!(stream().detiles.load(Acquire), 0);
        }).join().unwrap();
        assert_eq!(bus.detiles.load(Acquire), 0);
    }

    #[test]
    fn pressure_sources_combine_and_large_or_hybrid_cpus_never_shed() {
        use Pressure::*;
        for shed in [true, false] {
            let bus = StreamPressure::default();
            let active = if shed { Active } else { Calm };
            let severe = if shed { Critical } else { Calm };
            bus.publish(4, 1, false);
            assert_eq!(bus.sample(1, true, shed), active);
            bus.publish(16, 1, false);
            assert_eq!(bus.sample(1, true, shed), severe);
            let bus = StreamPressure::default();
            bus.detiles.store(8, Release);
            assert_eq!(bus.sample(1, true, shed), active);
            bus.detiles.store(24, Release);
            assert_eq!(bus.sample(2, true, shed), severe);
            bus.publish(0, 0, false);
            assert_eq!(bus.sample(500, true, shed), severe);
            assert!(!translate_inline(true, true, || unreachable!()));
            assert_eq!(translate_inline(true, false, || severe), shed);
            assert!(!translate_inline(true, false, || Calm));
            assert!(translate_inline(false, false, || unreachable!()));
        }
    }

    #[test]
    fn pressure_keeps_the_calm_pool_and_limits_boosts_during_bursts() {
        let count = AtomicUsize::new(0);
        for (logical, n) in [(6, 2), (8, 3), (12, 6), (16, 8)] {
            assert_eq!(background_limit(n, Pressure::Calm), n);
            assert_eq!(boost_cap(logical, n, Pressure::Calm), n);
            assert_eq!(background_limit(n, Pressure::Active), (n / 2).clamp(1, 3));
            let cap = boost_cap(logical, n, Pressure::Active);
            assert!(cap <= logical - 2);
            assert!(!reserve_boost(&count, cap, || false));
            for _ in 0..cap - 1 {
                assert!(reserve_boost(&count, cap - 1, || true));
            }
            assert!(!reserve_boost(&count, cap - 1, || unreachable!()));
            assert!(reserve_boost(&count, cap, || true));
            assert!(!reserve_boost(&count, cap, || unreachable!()));
            count.store(0, Release);
        }
    }

    #[test]
    fn concurrent_step_down_only_demotes_excess_workers_and_retries_failed_restores() {
        let count = AtomicUsize::new(8);
        let calls = AtomicUsize::new(0);
        let start = std::sync::Barrier::new(8);
        std::thread::scope(|scope| {
            for _ in 0..8 {
                scope.spawn(|| {
                    let slot = WorkerSlot::new();
                    let epoch = slot.begin_recording();
                    assert!(slot.boost_if_epoch_with(epoch, true, |_, _, _| true));
                    start.wait();
                    slot.demote_excess(&count, 3, |_, _, above| {
                        assert!(!above);
                        calls.fetch_add(1, Relaxed);
                        true
                    });
                    slot.end_recording();
                });
            }
        });
        assert_eq!(calls.load(Relaxed), 5);
        assert_eq!(count.load(Relaxed), 3);
        assert!(!claim_excess(&count, 3));
        let slot = WorkerSlot::new();
        let epoch = slot.begin_recording();
        assert!(slot.boost_if_epoch_with(epoch, true, |_, _, _| true));
        slot.demote_excess(&count, 2, |_, _, _| false);
        assert_eq!(count.load(Relaxed), 3);
        assert!(slot.is_boosted());
        slot.demote_excess(&count, 2, |_, _, _| true);
        assert_eq!(count.load(Relaxed), 2);
        assert!(!slot.is_boosted());
        slot.end_recording();
    }

    #[test]
    fn external_donation_ends_at_the_first_unblocked_chunk() {
        let r = job(false);
        let slot = WorkerSlot::new();
        let epoch = slot.begin_recording();
        assert!(slot.boost_if_epoch_with(epoch, false, |_, _, _| true));
        for (required, waiters) in [(false, 1), (true, 0), (false, 0)] {
            r.required.store(required, Release);
            r.waiters.store(waiters, Release);
            if should_demote(r.required.load(Acquire), r.waiters.load(Acquire) != 0) {
                assert!(slot.ensure_normal_with(|_, _, above| !above));
            }
            assert_eq!(slot.is_boosted(), required || waiters != 0);
        }
        slot.end_recording();
    }

    #[test]
    fn copies_and_compute_precede_graphics_without_reordering_equal_work() {
        let make = |kind, words| {
            let r = Arc::new(Recording::new(kind));
            r.required.store(true, Release);
            r.handed_words.store(words, Release);
            r
        };
        let [small, big, compute, copy] = [make(0, 90), make(0, 4000), make(2, 32), make(3, 32)];
        for by_size in [false, true] {
            let mut pending = [small.clone(), compute.clone(), big.clone(), copy.clone()];
            let mut queue = VecDeque::from(pending.clone());
            let expected = if by_size { [&compute, &copy, &big, &small] } else { [&compute, &copy, &small, &big] };
            for r in expected {
                assert!(Arc::ptr_eq(&take_required(&mut queue, by_size).unwrap(), r));
            }
            let queue = Mutex::new(ReadyQueue { queue: VecDeque::from(pending.clone()), idle: 3 });
            let (first, wake, _) = promote_pending(&mut pending, &queue, by_size, false, false);
            assert!(Arc::ptr_eq(&first.unwrap(), &compute));
            assert_eq!(wake, 3);
            for (got, want) in pending.iter().zip(expected) {
                assert!(Arc::ptr_eq(got, want));
            }
        }
    }

    #[cfg(windows)]
    #[test]
    fn rewrite_boost_is_lazy_and_restored_only_with_no_held_lanes() {
        use windows_sys::Win32::System::Threading::{GetCurrentThread, GetThreadPriority, SetThreadPriority};
        std::thread::spawn(|| {
            // SAFETY: all priority operations are local to this test worker.
            let thread = unsafe { GetCurrentThread() };
            let priority = || unsafe { GetThreadPriority(thread) };
            assert_ne!(unsafe { SetThreadPriority(thread, -1) }, 0);
            drop(Rewriting::begin());
            assert_eq!(priority(), -1);
            let guard = Rewriting::begin();
            assert_eq!(priority(), -1);
            table_writing(118);
            table_writing(118);
            table_writing(119);
            let enabled = priority_mode().peak_priority() > 0;
            assert_eq!(priority(), if enabled { 1 } else { -1 });
            assert_eq!(REWRITE_PREV_PRIO.get(), enabled.then_some(-1));
            HELD.with_borrow(|held| assert_eq!(held.len(), 2 * lanes()));
            drop(guard); // set_rewrite_priority asserts HELD is empty.
            assert_eq!(priority(), -1);
            assert_eq!(REWRITE_PREV_PRIO.get(), None);
        }).join().unwrap();
    }

    #[test]
    fn promotion_orders_only_pending_work_and_claims_each_recording_once() {
        let [small, big, tie, running, other] = std::array::from_fn(|_| job(false));
        small.handed.store(10, Release);
        small.translated.store(9, Release);
        big.handed.store(5, Release);
        tie.handed.store(7, Release);
        tie.translated.store(2, Release);
        running.handed.store(20, Release);
        let slots = [small.clone(), big.clone(), running.clone(), tie.clone(), big.clone()];
        for by_size in [false, true] {
            let mut pending = slots.clone();
            let queue = Mutex::new(ReadyQueue {
                queue: VecDeque::from([other.clone(), tie.clone(), small.clone(), big.clone()]),
                idle: 4,
            });
            let (first, wake, guard) = promote_pending(&mut pending, &queue, by_size, false, false);
            assert!(guard.is_none());
            let first = first.unwrap();
            assert_eq!(wake, 2);
            let expected = if by_size { [&big, &tie, &small] } else { [&small, &big, &tie] };
            assert!(Arc::ptr_eq(&first, expected[0]));
            let ready = held(&queue);
            assert_eq!(ready.queue.len(), 3);
            assert!(Arc::ptr_eq(&ready.queue[0], expected[1]));
            assert!(Arc::ptr_eq(&ready.queue[1], expected[2]));
            assert!(Arc::ptr_eq(&ready.queue[2], &other));
        }
    }

    #[test]
    fn c32_prefix_waiter_receives_a_real_signal_for_the_last_chunk_before_close() {
        let (rec, _, mut title) = closing_fixture();
        {
            let mut inner = held(&rec.inner);
            inner.chunks = vec![vec![]; 32];
            rec.handed.store(32, Release);
        }
        std::thread::scope(|scope| {
            let (tx, rx) = std::sync::mpsc::channel();
            let r = &rec;
            let waiter = scope.spawn(move || {
                let mut inner = held(&r.inner);
                tx.send(()).unwrap();
                while r.translated.load(Acquire) < 32 {
                    assert!(r.wait_for_prefix(inner, false, 32, std::time::Duration::from_secs(5)));
                    inner = held(&r.inner);
                }
                assert!(!inner.progress.has_readers());
                assert!(!inner.executing);
            });
            rx.recv().unwrap();
            assert!(rec.run(false).is_none());
            waiter.join().unwrap();
        });
        assert_eq!(rec.translated.load(Acquire), 32);
        assert_eq!(rec.waiters.load(Acquire), 0);
        assert!(!rec.done());
        {
            let mut inner = held(&rec.inner);
            inner.chunks.push(vec![CLOSE]);
            inner.advance(&rec.handed);
            inner.scheduled = true;
        }
        assert!(rec.run(false).is_none());
        assert!(rec.done());
        assert_eq!(rec.translated.load(Acquire), 33);
        title.thin.get_mut().unwrap().recording.take();
        free_fixture(&rec);
    }

    #[test]
    fn c32_running_guard_distinguishes_queued_running_and_finished_chunks() {
        let rec = job(false);
        {
            let mut inner = held(&rec.inner);
            inner.scheduled = true;
            inner.chunks.push(vec![42]);
        }
        assert!(rec.in_flight().is_none());
        let first = held(&rec.inner).next_chunk().unwrap();
        let owner = rec.in_flight().unwrap();
        assert!(rec.in_flight().is_none(), "contention must not block");
        drop(owner);
        held(&rec.inner).finish_chunk(first);
        assert!(rec.in_flight().is_none());
    }

    #[test]
    fn c31_finish_worker_publishes_close_to_sealed_waiter() {
        let (rec, _back, mut title) = closing_fixture();
        let mut retry = c31_finish::Retry::default();
        retry.observed(3, std::time::Duration::from_millis(1), false);
        std::thread::scope(|scope| {
            let (tx, rx) = std::sync::mpsc::channel();
            let r = &rec;
            let waiter = scope.spawn(move || {
                let mut inner = held(&r.inner);
                tx.send(()).unwrap();
                let mut saw_notification = false;
                for _ in 0..250 {
                    if r.done() { break; }
                    let timeout = retry.timeout(3, || c31_finish::can_park(true, 1, || false));
                    let notified = r.wait_for_change(inner, true, timeout);
                    saw_notification |= notified;
                    retry.observed(3, timeout, notified);
                    inner = held(&r.inner);
                }
                assert!(r.done());
                assert!(saw_notification);
                assert!(!inner.progress.has_readers());
            });
            rx.recv().unwrap();
            assert!(rec.run(false).is_none());
            waiter.join().unwrap();
        });
        assert_eq!(rec.waiters.load(Acquire), 0);
        title.thin.get_mut().unwrap().recording.take();
        free_fixture(&rec);
    }

    #[test]
    fn promotion_caps_wake_count_to_idle_workers_and_prefers_word_volume() {
        let [tiny_one_chunk, heavy_one_chunk, multi_chunk] = std::array::from_fn(|_| job(true));
        tiny_one_chunk.handed.store(1, Release);
        tiny_one_chunk.handed_words.store(4, Release);
        heavy_one_chunk.handed.store(1, Release);
        heavy_one_chunk.handed_words.store(360, Release);
        multi_chunk.handed.store(3, Release);
        multi_chunk.handed_words.store(1100, Release);
        multi_chunk.translated_words.store(384, Release); // 716 remaining > 360 > 4

        let mut pending = [tiny_one_chunk.clone(), heavy_one_chunk.clone(), multi_chunk.clone()];
        let queue = Mutex::new(ReadyQueue {
            queue: VecDeque::from([tiny_one_chunk.clone(), heavy_one_chunk.clone(), multi_chunk.clone()]),
            idle: 1,
        });
        let (first, wake, _) = promote_pending(&mut pending, &queue, true, false, false);
        assert!(Arc::ptr_eq(&first.unwrap(), &multi_chunk));
        // 2 remaining promoted items, but only 1 idle worker -> wake == 1.
        assert_eq!(wake, 1);
        let ready = held(&queue);
        assert!(Arc::ptr_eq(&ready.queue[0], &heavy_one_chunk));
        assert!(Arc::ptr_eq(&ready.queue[1], &tiny_one_chunk));
    }

    #[test]
    fn submission_waits_for_close_but_external_calls_see_each_chunk() {
        let rec = job(false);
        let mut inner = held(&rec.inner);
        assert!(!inner.needs_wake(true, &rec.waiters));
        rec.waiters.store(1, Release);
        assert!(!inner.needs_wake(false, &rec.waiters));
        assert!(inner.needs_wake(true, &rec.waiters));
        inner.progress.start(0);
        rec.waiters.fetch_add(1, AcqRel);
        assert!(inner.needs_wake(false, &rec.waiters));
        assert!(inner.needs_wake(true, &rec.waiters));
        inner.progress.end();
        rec.waiters.fetch_sub(1, Release);
        assert!(!inner.needs_wake(false, &rec.waiters));
        assert!(inner.needs_wake(true, &rec.waiters));
    }

    #[test]
    fn partial_and_close_waiters_are_notified_before_timeout() {
        let rec = job(false);
        // Exercise the real worker with a CPU-only back list. A live D3D
        // list must be reset before CLOSE, which this fixture never submits.
        let back = Box::into_raw(super::upload_tests::closed_list()) as usize;
        held(&rec.inner).back = back;
        rec.back_ptr.store(back, Release);
        for whole in [false, true] {
            {
                let mut inner = held(&rec.inner);
                inner.scheduled = true;
                inner.chunks.push(if whole { vec![CLOSE] } else { vec![] });
                inner.advance(&rec.handed);
            }
            std::thread::scope(|scope| {
                let (tx, rx) = std::sync::mpsc::channel();
                let r = &rec;
                let waiter = scope.spawn(move || {
                    let mut inner = held(&r.inner);
                    tx.send(()).unwrap();
                    while if whole { !r.done() } else { r.translated.load(Acquire) == 0 } {
                        assert!(r.wait_for_change(inner, whole, std::time::Duration::from_secs(5)));
                        inner = held(&r.inner);
                    }
                });
                rx.recv().unwrap();
                // The worker cannot acquire the lock until registration.
                assert!(rec.run(false).is_none());
                waiter.join().unwrap();
            });
            assert_eq!(rec.done(), whole);
            assert_eq!(rec.waiters.load(Acquire), 0);
            assert!(!held(&rec.inner).progress.has_readers());
        }
        let back = std::mem::take(&mut held(&rec.inner).back);
        rec.back_ptr.store(0, Release);
        // SAFETY: the scoped workers have joined. Reclaim the test fixture
        // here so the CPU-only list never enters the device recycling pool.
        unsafe { drop(Box::from_raw(back as *mut List)) };
    }

    /// HNH build (`LARP_HNH_DEUX_ETAGES=envoi`): a recording whose stream
    /// ends in CLOSE, with a CPU-only list of ours (as in
    /// `partial_and_close_waiters_are_notified_before_timeout`), and a title
    /// list written down that records into it.
    fn closing_fixture() -> (Arc<Recording>, usize, Box<List>) {
        let rec = job(false);
        let back = Box::into_raw(super::upload_tests::closed_list()) as usize;
        held(&rec.inner).back = back;
        rec.back_ptr.store(back, Release);
        {
            let mut inner = held(&rec.inner);
            inner.scheduled = true;
            inner.chunks.push(vec![CLOSE]);
            inner.advance(&rec.handed);
        }
        let mut title = super::upload_tests::closed_list();
        title.object = Object::new(&THIN_FUNCTIONS);
        held(&title.thin).recording = Some(rec.clone());
        (rec, back, title)
    }

    fn free_fixture(rec: &Arc<Recording>) {
        let back = std::mem::take(&mut held(&rec.inner).back);
        rec.back_ptr.store(0, Release);
        // SAFETY: no thread uses it any more. Reclaimed here so the CPU-only
        // list never enters the recycling pool.
        unsafe { drop(Box::from_raw(back as *mut List)) };
    }

    /// HNH build (`LARP_HNH_DEUX_ETAGES=envoi`): a submission closed on the
    /// title's thread is finished on another after the title let go of its
    /// recording (its reset, at once): the recording is not passed over, the
    /// finishing thread translates it itself (it was queued) and gives the
    /// same list of ours for each naming, kept until the recordings go.
    #[test]
    fn a_submission_closed_here_is_finished_elsewhere_after_a_reset() {
        let (rec, back, mut title) = closing_fixture();
        held(&READY).queue.push_back(rec.clone());
        let front: This = (&raw mut *title).cast_const().cast();
        let closed = close(&[front, front]);
        assert!(held(&title.thin).submitted);
        held(&title.thin).leave();
        assert!(held(&title.thin).recording.is_none());
        assert!(!rec.abandoned.load(Acquire), "a recording submitted is not passed over");
        assert!(!rec.done());
        let (lists, kept) = std::thread::scope(|scope| {
            scope
                .spawn(move || {
                    let (lists, kept) = finish(closed, true);
                    (lists.into_iter().map(|l| l as usize).collect::<Vec<_>>(), kept)
                })
                .join()
                .unwrap()
        });
        assert!(rec.done(), "translated by the thread that finished");
        assert!(!held(&READY).queue.iter().any(|r| Arc::ptr_eq(r, &rec)), "taken from the line");
        assert_eq!(lists, [back, back]);
        assert_eq!(Arc::strong_count(&rec), 3, "this test's and the two kept");
        drop(kept);
        assert_eq!(Arc::strong_count(&rec), 1);
        free_fixture(&rec);
    }

    #[test]
    fn c29_thin_reset_keeps_both_slots_when_worker_already_finished() {
        let (rec, back, mut title) = closing_fixture();
        let front: This = (&raw mut *title).cast_const().cast();
        let closed = close_inner(&[front, front], true);
        assert!(matches!(closed.pending, c29::Pending::Deferred(3)));
        title.thin.get_mut().unwrap().leave();
        assert!(!rec.abandoned.load(Acquire));
        assert_eq!(Arc::strong_count(&rec), 3);
        std::thread::scope(|scope| {
            scope.spawn(|| assert!(rec.run(false).is_none())).join().unwrap();
        });
        assert!(rec.done());
        let (lists, kept) = finish(closed, true);
        assert_eq!(lists, [back as This, back as This]);
        assert_eq!(Arc::strong_count(&rec), 3);
        drop(kept);
        assert_eq!(Arc::strong_count(&rec), 1);
        free_fixture(&rec);
    }

    /// HNH build (`LARP_HNH_DEUX_ETAGES=envoi`): finished elsewhere, a
    /// submission whose recording a thread of ours translates waits for it.
    #[test]
    fn a_finish_elsewhere_waits_for_the_thread_that_translates() {
        let (rec, back, mut title) = closing_fixture();
        let front: This = (&raw mut *title).cast_const().cast();
        let closed = close(&[front]);
        std::thread::scope(|scope| {
            let finishing = scope.spawn(move || {
                let (lists, _kept) = finish(closed, true);
                lists.into_iter().map(|l| l as usize).collect::<Vec<_>>()
            });
            std::thread::sleep(std::time::Duration::from_millis(5));
            assert!(!finishing.is_finished(), "it waits for the translation");
            // The thread of ours that is on it.
            assert!(rec.run(false).is_none());
            assert_eq!(finishing.join().unwrap(), [back]);
        });
        assert!(rec.done());
        drop(title);
        free_fixture(&rec);
    }

    #[test]
    fn active_batch_yields_only_background_work_with_a_queued_sibling() {
        for enabled in [false, true] {
            let [first, next, running, future, background, done] = std::array::from_fn(|_| job(false));
            done.done.store(true, Release);
            let mut batch = [first.clone(), running.clone(), next.clone(), next.clone(), done.clone()];
            let queue = Mutex::new(ReadyQueue {
                queue: VecDeque::from([future.clone(), first.clone(), next.clone()]),
                idle: 0,
            });
            let (inline, _, guard) = promote_pending(&mut batch, &queue, false, enabled, false);
            assert!(Arc::ptr_eq(&inline.unwrap(), &first));
            assert_eq!(guard.is_some(), enabled);
            assert_eq!(running.required.load(Acquire), enabled);
            assert!(!done.required.load(Acquire) && !future.required.load(Acquire));
            let mut ready = held(&queue);
            assert!(handoff(&mut ready.queue, &running, false).is_none());
            background.waiters.store(1, Release);
            assert!(handoff(&mut ready.queue, &background, false).is_none());
            background.waiters.store(0, Release);
            let taken = handoff(&mut ready.queue, &background, false);
            if enabled {
                assert!(Arc::ptr_eq(&taken.unwrap(), &next));
                assert!(Arc::ptr_eq(&ready.queue[0], &future) && Arc::ptr_eq(&ready.queue[1], &background));
            } else {
                assert!(taken.is_none());
                assert!(Arc::ptr_eq(&ready.queue[0], &next) && Arc::ptr_eq(&ready.queue[1], &future));
            }
            assert_eq!(ready.queue.len(), 2);
        }
    }

    #[test]
    fn active_batch_does_not_arm_for_an_empty_queue_or_just_the_inline_job() {
        let [one, running] = [job(false), job(false)];
        let queue = Mutex::new(ReadyQueue { queue: VecDeque::from([one.clone()]), idle: 0 });
        let mut batch = [one.clone(), one.clone(), running.clone()];
        for expected in [true, false] {
            let (inline, _, guard) = promote_pending(&mut batch, &queue, false, true, false);
            assert_eq!(inline.is_some(), expected);
            assert!(guard.is_none());
            assert!(!one.required.load(Acquire) && !running.required.load(Acquire));
        }
    }

    #[test]
    fn early_priority_is_stable_and_normal_work_stays_fifo() {
        let [a, b, c, d] = [job(false), job(true), job(false), job(true)];
        let mut queue = VecDeque::from([a.clone(), b.clone(), c.clone(), d.clone()]);
        let mut fifo = queue.clone();
        for expected in [&b, &d, &a, &c] {
            assert!(Arc::ptr_eq(&take_ready(&mut queue, true, false).unwrap(), expected));
        }
        assert!(queue.is_empty());
        for expected in [&a, &b, &c, &d] {
            assert!(Arc::ptr_eq(&take_ready(&mut fifo, false, true).unwrap(), expected));
        }
    }

    #[test]
    fn c27_drain_conservative_eligibility() {
        assert!(c27_sealed(false, false, false));
        assert!(c27_sealed(true, true, false));
        assert!(c27_sealed(true, false, true));
        assert!(!c27_sealed(false, true, false));
        assert!(!c27_sealed(false, false, true));
        let current = job(true);
        let urgent = job(true);
        let mut queue = VecDeque::from([urgent.clone()]);
        assert!(handoff(&mut queue, &current, true).is_none());
        assert_eq!(queue.len(), 1);
        assert!(Arc::ptr_eq(&queue[0], &urgent));
    }

    #[test]
    fn take_required_largest_first_picks_heaviest_and_breaks_ties_fifo() {
        let [bg, small, tie_a, huge, tie_b] = [job(false), job(true), job(true), job(true), job(true)];
        bg.handed_words.store(9999, Release);
        small.handed_words.store(100, Release);
        tie_a.handed_words.store(500, Release);
        huge.handed_words.store(2000, Release);
        tie_b.handed_words.store(500, Release);
        let mut queue = VecDeque::from([bg.clone(), small.clone(), tie_a.clone(), huge.clone(), tie_b.clone()]);
        for expected in [&huge, &tie_a, &tie_b, &small, &bg] {
            assert!(Arc::ptr_eq(&take_ready(&mut queue, true, true).unwrap(), expected));
        }
        assert!(queue.is_empty());
    }

    #[test]
    fn handoff_only_exchanges_a_background_job_for_a_required_one() {
        let active = job(false);
        let other = job(false);
        let small_urgent = job(true);
        let big_urgent = job(true);
        small_urgent.handed_words.store(120, Release);
        big_urgent.handed_words.store(900, Release);
        let mut queue = VecDeque::from([other.clone()]);
        let mut inner = held(&active.inner);
        inner.scheduled = true;
        inner.chunks.extend([vec![0], vec![11], vec![22]]);
        let first = inner.next_chunk().unwrap();
        inner.finish_chunk(first);
        assert!(inner.has_pending());
        assert!(handoff(&mut queue, &active, true).is_none());
        queue.push_back(small_urgent.clone());
        queue.push_back(big_urgent.clone());
        active.waiters.store(1, Release);
        assert!(handoff(&mut queue, &active, true).is_none());
        active.waiters.store(0, Release);
        active.required.store(true, Release);
        assert!(handoff(&mut queue, &active, true).is_none());
        active.required.store(false, Release);
        assert!(Arc::ptr_eq(&handoff(&mut queue, &active, true).unwrap(), &big_urgent));
        assert_eq!(queue.len(), 3);
        assert!(Arc::ptr_eq(&queue[0], &other));
        assert!(Arc::ptr_eq(&queue[1], &small_urgent));
        assert!(Arc::ptr_eq(&queue[2], &active));
        assert!(inner.scheduled);
        drop(inner);
        let resumed = queue.pop_back().unwrap();
        let mut inner = held(&resumed.inner);
        for value in [11, 22] {
            let next = inner.next_chunk().unwrap();
            assert_eq!(next, [value]);
            inner.finish_chunk(next);
        }
        assert!(!inner.has_pending());
        assert_eq!(inner.take_finished(), [vec![0], vec![11], vec![22]]);
    }

    #[test]
    fn outgoing_owner_does_not_clear_a_successor_after_handoff() {
        let first = WorkerSlot::new();
        let next = WorkerSlot::new();
        let token = pack_owner(0, first.begin_recording());
        let owner = AtomicU64::new(token);
        let outgoing = OwnerGuard {
            owner: &owner,
            worker: &first,
            token,
        };

        let successor = pack_owner(1, next.begin_recording());
        owner.store(successor, Release);
        let incoming = OwnerGuard {
            owner: &owner,
            worker: &next,
            token: successor,
        };
        drop(outgoing);
        assert_eq!(owner.load(Acquire), successor);
        assert_eq!(first.epoch.load(Acquire), 2);
        assert_eq!(next.epoch.load(Acquire), 1);
        drop(incoming);
        assert_eq!(owner.load(Acquire), 0);
        assert_eq!(next.epoch.load(Acquire), 2);
    }

    #[test]
    fn worker_priority_inheritance_boosts_matching_epoch_and_restores_cleanly() {
        use std::sync::atomic::AtomicI32;

        let slot = WorkerSlot::new();
        held(&slot.ctrl).handle = 0x1234;
        let level = AtomicI32::new(0);
        let calls = AtomicU64::new(0);
        let mock_set = |handle: usize, is_self: bool, above: bool| {
            if handle == 0 && !is_self {
                return false;
            }
            calls.fetch_add(1, Relaxed);
            level.store(i32::from(above), Relaxed);
            true
        };

        // Even epoch (idle): external boost is rejected.
        assert!(!slot.boost_if_epoch_with(0, false, mock_set));
        assert!(!slot.is_boosted());
        assert_eq!(calls.load(Relaxed), 0);

        // Begin recording (epoch 1, odd): external boost succeeds once and is idempotent.
        let ep1 = slot.begin_recording();
        assert_eq!(ep1, 1);
        let packed = pack_owner(3, ep1);
        assert_eq!(unpack_owner(packed), Some((3, 1)));
        assert_eq!(unpack_owner(0), None);
        assert!(slot.boost_if_epoch_with(ep1, false, mock_set));
        assert!(slot.is_boosted());
        assert_eq!(level.load(Relaxed), 1);
        assert_eq!(calls.load(Relaxed), 1);
        // Redundant boost does not repeat the OS call.
        assert!(!slot.boost_if_epoch_with(ep1, true, mock_set));
        assert_eq!(calls.load(Relaxed), 1);

        // End recording (epoch 2, even): restore drops priority back to NORMAL.
        slot.end_recording();
        assert!(slot.ensure_normal_with(mock_set));
        assert!(!slot.is_boosted());
        assert_eq!(level.load(Relaxed), 0);
        assert_eq!(calls.load(Relaxed), 2);
        // Second restore is a lock-free no-op.
        assert!(!slot.ensure_normal_with(mock_set));
        assert_eq!(calls.load(Relaxed), 2);

        // Start a second recording (epoch 3): stale epoch 1 boost is ignored.
        let ep3 = slot.begin_recording();
        assert_eq!(ep3, 3);
        assert!(!slot.boost_if_epoch_with(ep1, false, mock_set));
        assert!(!slot.is_boosted());
        assert_eq!(calls.load(Relaxed), 2);

        // Missing handle rejects non-self external boost, but still allows self boost.
        held(&slot.ctrl).handle = 0;
        assert!(!slot.boost_if_epoch_with(ep3, false, mock_set));
        assert!(!slot.is_boosted());
        assert!(slot.boost_if_epoch_with(ep3, true, mock_set));
        assert!(slot.is_boosted());
        slot.end_recording();
        assert!(slot.ensure_normal_with(mock_set));
        assert_eq!(level.load(Relaxed), 0);
    }

    #[test]
    fn worker_priority_restore_falls_back_to_the_current_thread() {
        let slot = WorkerSlot::new();
        held(&slot.ctrl).handle = 0x1234;
        let ep = slot.begin_recording();
        assert!(slot.boost_if_epoch_with(ep, false, |_, _, _| true));
        slot.end_recording();

        let mut calls = Vec::new();
        assert!(slot.ensure_normal_with(|handle, is_self, above| {
            calls.push((handle, is_self, above));
            handle == 0 && is_self
        }));
        assert_eq!(calls, [(0x1234, true, false), (0, true, false)]);
        assert!(!slot.is_boosted());
        assert!(!held(&slot.ctrl).boosted);
    }

    #[test]
    fn worker_priority_restore_bounds_failed_attempts_and_can_recover() {
        for handle in [0, 0x1234] {
            let slot = WorkerSlot::new();
            held(&slot.ctrl).handle = handle;
            let ep = slot.begin_recording();
            assert!(slot.boost_if_epoch_with(ep, true, |_, _, _| true));
            slot.end_recording();

            let mut calls = 0;
            assert!(!slot.ensure_normal_with(|_, _, _| {
                calls += 1;
                assert!(calls <= 2);
                false
            }));
            assert_eq!(calls, if handle == 0 { 1 } else { 2 });
            assert!(slot.is_boosted());
            assert!(held(&slot.ctrl).boosted);
            assert!(slot.ensure_normal_with(|_, _, _| true));
            assert!(!slot.is_boosted());
        }
    }

    #[test]
    fn worker_priority_inheritance_never_stays_stuck_boosted_under_concurrent_finish() {
        use std::sync::atomic::AtomicI32;

        struct StopBooster<'a>(&'a AtomicBool);
        impl Drop for StopBooster<'_> {
            fn drop(&mut self) {
                self.0.store(true, Release);
            }
        }

        let slot = WorkerSlot::new();
        held(&slot.ctrl).handle = 0x5678;
        let level = AtomicI32::new(0);
        let mock_set = |_handle: usize, _is_self: bool, above: bool| {
            level.store(i32::from(above), Release);
            true
        };
        let owner = AtomicU64::new(0);
        let done = AtomicBool::new(false);

        std::thread::scope(|scope| {
            let booster = scope.spawn(|| {
                while !done.load(Acquire) {
                    if let Some((_, ep)) = unpack_owner(owner.load(Acquire)) {
                        slot.boost_if_epoch_with(ep, false, mock_set);
                    }
                    std::hint::spin_loop();
                }
            });
            // Drop before scope joins the booster, including on assertion panic.
            let stop = StopBooster(&done);
            for _ in 0..4_000 {
                let ep = slot.begin_recording();
                owner.store(pack_owner(0, ep), Release);
                std::hint::spin_loop();
                owner.store(0, Release);
                slot.end_recording();
                slot.ensure_normal_with(mock_set);
                // A stale booster can transiently publish true before rejecting
                // this epoch. Inspect only the state committed under ctrl.
                let ctrl = held(&slot.ctrl);
                assert!(!ctrl.boosted);
                assert!(!slot.is_boosted());
                assert_eq!(level.load(Acquire), 0);
            }
            drop(stop);
            booster.join().unwrap();
        });
        assert!(!slot.is_boosted());
        assert_eq!(level.load(Acquire), 0);
    }

    #[test]
    fn closed_front_releases_its_chunk_buffer_instead_of_hoarding_it() {
        let mut front = Front::default();
        front.begin(0, std::ptr::null());
        // The pool is shared by every test: its buffer may be smaller than a chunk.
        assert!(front.words.capacity() > 0);
        let recording = front.recording.clone().unwrap();
        held(&recording.inner).scheduled = true;
        front.close();
        assert!(front.words.is_empty());
        assert_eq!(front.words.capacity(), 0);
        assert!(recording.remaining_work() > 0);
    }
}

#[cfg(test)]
mod pool_tests {
    use super::*;

    #[test]
    fn the_pool_keeps_at_most_its_bytes() {
        let mut pool = Pool::new();
        // 1,024 streams grown to the most a stream may be kept at: 48 MiB
        // without the ceiling.
        for _ in 0..1024 {
            pool.keep(&mut Vec::with_capacity(16 * CHUNK));
        }
        assert!(pool.bytes <= POOL_BYTES, "{} bytes kept", pool.bytes);
        assert_eq!(pool.bytes, pool.streams.iter().map(|s| s.capacity() * 8).sum::<usize>());
        // Bigger than a stream is kept at: freed.
        let before = pool.streams.len();
        let mut pool2 = Pool::new();
        pool2.keep(&mut Vec::with_capacity(16 * CHUNK + 1));
        assert!(pool2.streams.is_empty() && pool2.bytes == 0);
        // Taking gives the bytes back, and room for another.
        let mut s = pool.take().expect("a stream kept");
        assert!(s.is_empty());
        assert_eq!(pool.streams.len(), before - 1);
        assert_eq!(pool.bytes, pool.streams.iter().map(|s| s.capacity() * 8).sum::<usize>());
        pool.keep(&mut s);
        assert_eq!(pool.streams.len(), before);
        assert!(pool.bytes <= POOL_BYTES);
    }

    #[test]
    fn only_accepted_streams_transfer_their_storage() {
        let mut pool = Pool::new();
        let mut oversized = vec![7; 16 * CHUNK + 1];
        pool.keep(&mut oversized);
        assert_eq!(oversized.len(), 16 * CHUNK + 1);

        let mut reused = vec![9; CHUNK];
        let storage = reused.as_ptr();
        pool.keep(&mut reused);
        assert_eq!(reused.capacity(), 0);
        let buffer = pool.take().unwrap();
        assert_eq!(buffer.as_ptr(), storage);
        assert!(buffer.is_empty());
        assert_eq!(pool.bytes, 0);
    }

    #[test]
    fn streams_fill_local_slots_before_the_shared_pool_and_skip_oversized_buffers() {
        std::thread::spawn(|| {
            let mut streams = vec![vec![1; 16 * CHUNK + 1], vec![2; CHUNK]];
            let first = streams[1].as_ptr();
            streams.extend((1..TLS_WORDS_MAX).map(|_| vec![3; CHUNK]));
            let shared = Mutex::new(Pool::new());
            let a = vec![4; CHUNK];
            let b = vec![5; 2 * CHUNK];
            let storage = [a.as_ptr(), b.as_ptr()];
            let bytes = (a.capacity() + b.capacity()) * 8;
            streams.extend([a, vec![6; 16 * CHUNK + 1], b]);

            give_back_to(streams, &shared);
            TLS_WORDS.with_borrow(|local| {
                assert_eq!(local.len(), TLS_WORDS_MAX);
                assert_eq!(local[0].as_ptr(), first);
                assert!(local.iter().all(Vec::is_empty));
            });
            let mut pool = shared.into_inner().unwrap();
            assert_eq!(pool.streams.len(), 2);
            assert_eq!(pool.bytes, bytes);
            for ptr in storage.into_iter().rev() {
                let stream = pool.take().unwrap();
                assert!(stream.is_empty());
                assert_eq!(stream.as_ptr(), ptr);
            }
            assert_eq!(pool.bytes, 0);
        })
        .join()
        .unwrap();
    }

    #[test]
    fn streams_of_the_usual_size_are_kept_as_before() {
        let mut pool = Pool::new();
        for _ in 0..2000 {
            pool.keep(&mut Vec::with_capacity(chunk() + 256));
        }
        // The count, not the bytes, is what stops them (5 MiB < 8 MiB).
        assert_eq!(pool.streams.len(), 1024);
        let mut extra = vec![42; CHUNK];
        pool.keep(&mut extra);
        assert_eq!(extra.len(), CHUNK);
        assert!(pool.bytes <= POOL_BYTES);
        while pool.take().is_some() {}
        assert_eq!(pool.bytes, 0);
    }
}

#[cfg(test)]
mod table_tests {
    use super::*;

    /// Methods of the list table that a list written down may keep as they
    /// are: they do not touch the list's host side, or only for PIX (a
    /// front list has no host list, so its markers are logged only).
    fn kept_as_is() -> [*const (); 6] {
        [
            super::super::list_query as *const (),
            super::super::list_release as *const (),
            object::parent_device as *const (),
            super::super::list_type as *const (),
            super::super::ignored_state as *const (),
            super::super::driver_hint as *const (),
        ]
    }

    /// Every method the list table implements is written down by a list
    /// whose calls are written down, or is one of [`kept_as_is`]: a method
    /// added to the table later and not written down would reach the front
    /// list, which has no host list, and its call would be lost.
    #[test]
    fn every_implemented_list_method_is_written_down_or_kept_on_purpose() {
        let missing = object::d3d12_object(object::missing_table::<LIST, 160>());
        let kept = kept_as_is();
        for newer in [false, true] {
            let plain = super::super::list_table(newer);
            let thin = table(newer);
            for slot in 0..160 {
                if plain[slot] == missing[slot] {
                    assert_eq!(thin[slot], missing[slot], "slot {slot} (newer {newer}) is new in the thin table only");
                    continue;
                }
                if kept.contains(&plain[slot]) {
                    continue;
                }
                assert_ne!(
                    thin[slot], plain[slot],
                    "slot {slot} (newer {newer}): implemented by the list table but not written down (thin::MINE)"
                );
            }
        }
    }
}

#[cfg(test)]
mod chunk_tests {
    use super::*;

    #[test]
    fn appending_during_translation_preserves_order_and_word_addresses() {
        let mut inner = Inner::default();
        inner.chunks.push(vec![0]);
        let first = inner.next_chunk().unwrap();
        let words = first.as_ptr();
        for i in 1..=128 {
            inner.chunks.push(vec![i]);
        }
        inner.finish_chunk(first);
        for i in 1..=128 {
            let next = inner.next_chunk().unwrap();
            assert_eq!(next, [i]);
            inner.finish_chunk(next);
        }
        assert!(inner.next_chunk().is_none());
        let slots = inner.chunks.as_ptr();
        let kept = inner.take_finished();
        assert_eq!(kept.as_ptr(), slots);
        assert_eq!(kept.len(), 129);
        assert_eq!(kept[0].as_ptr(), words);
        assert_eq!(kept[128], [128]);
        assert!(inner.chunks.is_empty());
        assert_eq!(inner.finished, 0);
    }

    #[test]
    fn close_recycles_only_the_completed_prefix() {
        let mut inner = Inner::default();
        inner.chunks.extend([vec![1], vec![2], vec![3]]);
        let first = inner.next_chunk().unwrap();
        inner.finish_chunk(first);
        assert_eq!(inner.take_finished(), [vec![1]]);
        let second = inner.next_chunk().unwrap();
        assert_eq!(second, [2]);
        inner.finish_chunk(second);
        inner.chunks.push(vec![4]);
        assert_eq!(inner.take_all(), [vec![3], vec![4], vec![2]]);
    }

    #[test]
    fn drop_skips_the_slot_of_a_lost_chunk() {
        let mut inner = Inner::default();
        inner.chunks.extend([vec![1], vec![2], vec![3]]);
        let first = inner.next_chunk().unwrap();
        inner.finish_chunk(first);
        drop(inner.next_chunk().unwrap());
        assert_eq!(inner.take_all(), [vec![3], vec![1]]);
    }

    #[test]
    fn hand_over_counts_nonempty_chunks_across_a_pause() {
        let mut front = Front::default();
        front.begin(0, std::ptr::null());
        let recording = front.recording.clone().unwrap();
        // Reserve the job here so no global worker races either drain.
        held(&recording.inner).scheduled = true;
        let words = front.words.as_ptr();
        front.hand_over();
        front.hand_over();
        assert_eq!(recording.handed.load(Acquire), 1);
        assert!(recording.run(true).is_none());
        assert_eq!(recording.translated.load(Acquire), 1);
        assert!(!recording.done());
        {
            let mut inner = held(&recording.inner);
            assert!(!inner.scheduled && !inner.has_pending());
            assert_eq!(inner.finished, 1);
            assert_eq!(inner.chunks[0].as_ptr(), words);
            assert_eq!(inner.chunks[0][0] & 0xffff, RESET);
            inner.scheduled = true;
        }
        front.close();
        front.close();
        assert_eq!(recording.handed.load(Acquire), 2);
        assert_eq!(recording.translated.load(Acquire), 1);
        assert!(recording.run(false).is_none());
        assert_eq!(recording.translated.load(Acquire), 2);
        assert!(recording.done());
        let inner = held(&recording.inner);
        assert!(inner.closed && !inner.scheduled);
        assert!(inner.chunks.is_empty());
        assert_eq!(inner.finished, 0);
    }
}

#[cfg(test)]
mod table_lock_tests {
    use super::*;

    /// No lock of table `i` is held for writing.
    fn free(i: usize) -> bool {
        LOCKS[i][..lanes()].iter().all(|s| s.0.try_read().is_ok())
    }

    #[test]
    fn a_rewrite_covers_the_inline_lane_and_every_worker_until_drop() {
        const TABLE: usize = 23;
        let rewrite = Rewriting::begin();
        table_writing(TABLE as u32);
        table_writing(TABLE as u32);
        assert_eq!(HELD.with_borrow(Vec::len), lanes());
        for shard in &LOCKS[TABLE][..lanes()] {
            assert!(matches!(shard.0.try_read(), Err(std::sync::TryLockError::WouldBlock)));
        }
        drop(rewrite);
        assert!(free(TABLE));
        assert!(HELD.with_borrow(Vec::is_empty));
    }

    #[test]
    fn a_rewrite_keeps_draws_from_the_tables_it_writes_and_no_others() {
        // Outside a rewrite nothing is taken.
        table_writing(6);
        assert!(free(6));
        let rewrite = Rewriting::begin();
        assert!(free(6) && free(9));
        table_writing(6);
        table_writing(6);
        assert!(!free(6) && free(9));
        // A second table of the same rewrite (a block's setter binding another).
        table_writing(9);
        assert!(!free(6) && !free(9));
        drop(rewrite);
        assert!(free(6) && free(9) && !rewriting());
    }
}

#[cfg(test)]
mod packing_193_tests {
    use super::*;

    #[test]
    fn exact_bytes_for_reused_words_odd_tails_and_growth() {
        let data = [0xa5u8; 8193];
        let mut expected = Vec::new();
        let mut packed = vec![u64::MAX; 1024];
        packed.clear();
        for n in (0..=72).chain([3071, 3072, 3073, 8193]) {
            let blobs = [&data[..n], &data[..0], &data[..n % 11]];
            let args = [0x1234, n as u64];
            pack_command(&mut expected, TARGETS, &args, &blobs, false);
            pack_command(&mut packed, TARGETS, &args, &blobs, true);
            assert_eq!(packed, expected);
        }
        assert_eq!(commands(&packed).count(), 77);
    }

    /// HNH (`LARP_CARD_TIMES`): the phase ahead of a chunk is read as such, and whoever reads the
    /// stream call by call passes over it.
    #[test]
    fn the_phase_of_a_chunk_is_not_one_of_its_calls() {
        let mut chunk = Vec::new();
        pack_command(&mut chunk, VIEWPORTS, &[0], &[], false);
        pack_command(&mut chunk, SCISSORS, &[0], &[], false);
        let mut with = vec![PHASE, 78];
        with.extend_from_slice(&chunk);
        let abandoned = AtomicBool::new(false);
        let without = translate(std::ptr::null(), &chunk, &abandoned);
        assert_eq!(without.0, 2);
        assert_eq!(translate(std::ptr::null(), &with, &abandoned), without);
        // Counted (`LARP_HNH_DESSINS_ETAPE`), the piece is of its phase, with its calls; a piece of no phase is of none.
        with[1] = 203;
        let (r, compte) = crate::hnh_passes::compter(203, || translate(std::ptr::null(), &with, &abandoned));
        assert_eq!((r, compte), (without, [1, 0, 0, without.0]));
        let (r, compte) = crate::hnh_passes::compter(203, || translate(std::ptr::null(), &chunk, &abandoned));
        assert_eq!((r, compte), (without, [0; 4]));
        with[1] = 78;
        let read: Vec<_> = commands(&with).collect();
        assert_eq!((read.len(), read[0]), (3, (PHASE & 0xffff, &[78u64][..])));
        assert!([RESET, CLOSE, UPLOAD, ROOT_VIEW].iter().all(|&op| op != PHASE & 0xffff));
    }

    #[test]
    fn hand_over_never_splits_a_payload_at_or_beyond_the_chunk_boundary() {
        for packed in [false, true] {
            for len in [CHUNK - 1, CHUNK, CHUNK + 1, 2 * CHUNK] {
                let mut f = Front::default();
                f.begin(0, std::ptr::null());
                let rec = f.recording.clone().unwrap();
                // Own the scheduling slot for the test. No global worker runs.
                held(&rec.inner).scheduled = true;
                let data = vec![0xceu8; (len - f.words.len() - 2) * 8 - 1];
                f.put_payload(TARGETS, &[1], &[&data], packed);
                assert_eq!(rec.handed.load(Acquire), u64::from(len >= CHUNK));
                f.hand_over();
                let inner = held(&rec.inner);
                assert_eq!(inner.chunks.len(), 1);
                assert_eq!(inner.chunks[0].len(), len);
                assert_eq!(commands(&inner.chunks[0]).count(), 2);
            }
        }
    }

    #[test]
    fn barrier_headers_order_and_payloads_match_through_inline_limit() {
        let mut data = [[0u8; 64]; INLINE_GROUPS + 1];
        for (i, bytes) in data.iter_mut().enumerate() {
            bytes[0] = i as u8 + 1;
        }
        // All resource fields are null. No device or worker is needed.
        for n in 1..=data.len() {
            let groups: Vec<Group> = (0..n).map(|i| Group {
                kind: (i % 3) as u32,
                count: u32::from(i != 3),
                records: data[i].as_ptr(),
            }).collect();
            let encode = |packed| {
                let mut f = Front::default();
                f.begin(0, std::ptr::null());
                record_groups(&mut f, &groups, packed);
                assert!(f.refs.is_empty());
                std::mem::take(&mut f.words)
            };
            let stream = encode(true);
            assert_eq!(stream, encode(false));
            let (op, w) = commands(&stream).nth(1).unwrap();
            assert_eq!(op, BARRIER_GROUPS);
            assert_eq!(&w[..2], &[n as u64, 1]);
            for packed in [false, true] {
                with_decoded_groups(w, n, packed, |decoded| {
                    assert_eq!(decoded.len(), n);
                    for (g, source) in decoded.iter().zip(&groups) {
                        assert_eq!((g.kind, g.count), (source.kind, source.count));
                        let len = group_record_size(g.kind).unwrap() * g.count as usize;
                        assert_eq!(g.records.is_null(), len == 0);
                        assert_eq!(bytes_of(g.records, len), bytes_of(source.records, len));
                    }
                });
            }
        }
    }
}

#[cfg(test)]
mod ref_transfer_tests {
    use super::{transfer_refs, trim_front_refs, MAX_FRONT_REFS};

    #[test]
    fn first_transfer_moves_storage_then_reuses_only_empty_scratch() {
        let mut recording = Vec::new();
        let mut front = vec![3usize, 7, 3];
        let first = front.as_ptr();
        transfer_refs(&mut recording, &mut front, true);
        assert_eq!(recording.as_ptr(), first);
        assert_eq!(front.capacity(), 0);
        front.extend([9, 7]);
        let scratch = front.as_ptr();
        for _ in 0..64 {
            transfer_refs(&mut recording, &mut front, true);
            trim_front_refs(&mut front, false);
            assert!(front.is_empty());
            assert_eq!(front.as_ptr(), scratch);
            front.extend([9, 7]);
            assert_eq!(front.as_ptr(), scratch);
        }
        transfer_refs(&mut recording, &mut front, true);
        trim_front_refs(&mut front, true);
        assert_eq!(front.capacity(), 0);
        assert_eq!(recording.len(), 3 + 65 * 2);
    }

    #[test]
    fn same_release_sequence_for_empty_duplicate_and_oversize_chunks() {
        let mut reference = Vec::new();
        let mut active = Vec::new();
        let mut front = Vec::new();
        for n in [0, 3, 9, 0, MAX_FRONT_REFS + 1, 0, 19, 2, 0] {
            front.extend((0..n).map(|i| 1 + i % 5));
            let mut original = front.clone();
            transfer_refs(&mut reference, &mut original, false);
            transfer_refs(&mut active, &mut front, true);
            assert_eq!(active, reference);
            assert!(front.is_empty() && original.is_empty());
            trim_front_refs(&mut front, false);
            assert!(front.capacity() <= MAX_FRONT_REFS);
            if n > MAX_FRONT_REFS {
                assert_eq!(front.capacity(), 0);
            }
        }
        trim_front_refs(&mut front, true);
        assert_eq!(front.capacity(), 0);
    }
}

#[cfg(test)]
mod hnh_derriere_tests;
#[cfg(test)]
mod hnh_tete_tests;

#[cfg(test)]
mod upload_tests {
    use super::super::*;

    pub(super) fn closed_list() -> Box<List> {
        let mut list = boxed(0, std::ptr::null(), Made::Front);
        list.object = Object::new(&NEWER_LIST_FUNCTIONS);
        list.thin.get_mut().unwrap().closed = true;
        list
    }

    /// A list closed (or never recorded) still gets a block, aligned and
    /// kept until its next reset, as without the deferral: the title reads
    /// through the pointer it is given.
    #[test]
    fn a_closed_list_still_gets_an_upload_block() {
        let mut list = closed_list();
        let this: This = (&raw mut *list).cast_const().cast();
        let place = super::allocate_upload(this, 100, 256);
        assert!(!place.is_null());
        assert_eq!(place as usize % 256, 0);
        // SAFETY: 100 bytes were handed out.
        unsafe { std::ptr::write_bytes(place, 0xab, 100) };
        assert_eq!(list.thin.get_mut().unwrap().unrecorded.len(), 1);
        assert!(list.thin.get_mut().unwrap().words.is_empty(), "nothing is written down on a closed list");
    }

    #[test]
    fn reset_and_drop_release_only_unhanded_uploads() {
        use super::{Front, Upload, UPLOAD, RESET};
        use std::sync::Arc;

        let owners = Arc::new(());
        let record = |front: &mut Front| {
            let upload = Box::new(Upload {
                block: vec![0; 64],
                place: 0,
                size: 64,
                _lifetime: Some(owners.clone()),
            });
            front.put(UPLOAD, &[Box::into_raw(upload) as u64]);
        };
        let mut front = Front::default();
        front.begin(0, std::ptr::null());
        record(&mut front);
        // A payload can look like an upload header. Only visit command boundaries.
        front.put(RESET, &[UPLOAD | (1 << 16), 0]);
        record(&mut front);
        assert_eq!(Arc::strong_count(&owners), 3);
        front.begin(0, std::ptr::null());
        assert_eq!(Arc::strong_count(&owners), 1);
        record(&mut front);
        drop(front);
        assert_eq!(Arc::strong_count(&owners), 1);
    }

    #[test]
    fn a_worker_still_owns_uploads_after_the_front_is_dropped() {
        let mut list = closed_list();
        list.thin.get_mut().unwrap().begin(0, std::ptr::null());
        let recording = list.thin.get_mut().unwrap().recording.clone().unwrap();
        super::held(&recording.inner).scheduled = true;
        let this: This = (&raw mut *list).cast_const().cast();
        let place = super::allocate_upload(this, 64, 16);
        assert!(!place.is_null());
        list.thin.get_mut().unwrap().hand_over();
        drop(list);
        // No worker was scheduled. Only this drain can take the upload.
        assert!(recording.run(false).is_none());
        assert_eq!(recording.translated.load(std::sync::atomic::Ordering::Acquire), 1);
        let back = recording.back();
        assert!(!back.is_null());
        let back = locked_recording(back);
        let blocks = &back.uploads;
        assert!(blocks.iter().any(|block| {
            let range = block.as_ptr_range();
            range.contains(&place.cast_const()) && range.end as usize - place as usize >= 64
        }));
    }

    #[test]
    fn deferred_recording_pins_com_objects_until_drop() {
        use std::sync::atomic::{AtomicBool, Ordering};
        #[repr(C)]
        struct Dummy {
            object: Object,
            dropped: *const AtomicBool,
        }
        impl Drop for Dummy {
            fn drop(&mut self) {
                unsafe { (*self.dropped).store(true, Ordering::SeqCst) };
            }
        }
        extern "system" fn dummy_release(this: This) -> u32 {
            object::release_boxed::<Dummy>(this)
        }
        static DUMMY_TABLE: Table<8> = {
            let mut f = object::missing_table::<{ object::PIPELINE }, 8>();
            f[2] = dummy_release as *const ();
            Table(f)
        };

        let dropped = AtomicBool::new(false);
        let dummy = Box::into_raw(Box::new(Dummy {
            object: Object::new(&DUMMY_TABLE),
            dropped: &dropped,
        }))
        .cast_const()
        .cast::<Object>();
        object::add_ref(dummy); // title's initial ref = 1

        let mut list = closed_list();
        let this: This = (&raw mut *list).cast_const().cast();
        // Closed list must not retain.
        list.thin.get_mut().unwrap().retain(dummy);
        assert!(list.thin.get_mut().unwrap().refs.is_empty());

        // Begin a recording and bind `dummy` as pipeline.
        list.thin.get_mut().unwrap().begin(0, dummy);
        // Repeated consecutive bind is deduplicated (still 1 retained ref).
        super::set_pipeline(this, dummy);
        assert_eq!(list.thin.get_mut().unwrap().refs.len(), 1);

        // Simulate title releasing its own reference while the deferred recording is still live!
        assert_eq!(dummy_release(dummy), 1);
        assert!(!dropped.load(Ordering::SeqCst), "recording must keep COM object alive");

        // Leaving/dropping the recording must release the pinned ref and free `Dummy`.
        list.thin.get_mut().unwrap().leave();
        assert!(dropped.load(Ordering::SeqCst), "pinned COM object must be released when recording ends");
    }

    #[test]
    fn backs_cache_is_bounded() {
        // HNH build: R3's bound for each of the two kinds.
        assert_eq!(super::BACKS_MOST, 256);
    }

    #[test]
    fn concurrent_thin_handoff_detach_and_tables_done_share_one_recording() {
        use std::sync::atomic::{AtomicUsize, Ordering};

        let mut back = closed_list();
        let data = back.recorded.get_mut().unwrap();
        data.uploads.push(vec![42]);
        data.state.set_quad_mask(0x1234);
        let addr = (&raw mut *back) as usize;
        let mut front = closed_list();
        front.object = Object::new(&THIN_FUNCTIONS);
        let recording = Arc::new(super::Recording::new(0));
        // Publish a completed, fixture-owned back without putting it in
        // the worker pool. Both lists live until all submitters have joined.
        recording.back_ptr.store(addr, Ordering::Release);
        recording.done.store(true, Ordering::Release);
        front.thin.get_mut().unwrap().recording = Some(recording);
        let title = (&raw mut *front) as usize;
        let barrier = std::sync::Barrier::new(4);
        let transfers = AtomicUsize::new(0);
        std::thread::scope(|scope| {
            for worker in 0..4 {
                let barrier = &barrier;
                let transfers = &transfers;
                scope.spawn(move || {
                    barrier.wait();
                    for _ in 0..64 {
                        let lists = super::submitted(&[title as This, title as This]);
                        assert_eq!(lists, [addr as This; 2]);
                        assert_eq!(super::submitted_as(title as This), addr as This);
                        if worker < 2 {
                            tables_done(&lists);
                            continue;
                        }
                        if worker == 2 {
                            assert!(detach(&lists).0.is_empty());
                        } else {
                            assert!(detach_parts(&lists).is_empty());
                        }
                        // A hostless fixture cannot swap a D3D12 list. Exercise
                        // the same payload transfer under the production guard.
                        let (uploads, _state) = locked_recording(lists[0]).take_payload();
                        if !uploads.is_empty() {
                            assert_eq!(uploads, [vec![42]]);
                            transfers.fetch_add(1, Ordering::Relaxed);
                        }
                    }
                });
            }
        });
        assert!(front.thin.get_mut().unwrap().submitted);
        assert_eq!(transfers.load(Ordering::Relaxed), 1);
    }

    #[test]
    fn sharded_list_counters_and_direct_translate_accumulate_draws_and_dispatches() {
        // Keep the unwind check in this test so no parallel counter drain
        // can consume its increments.
        let _ = super::super::take_counts();
        let unwound = std::panic::catch_unwind(|| {
            let _counts = ChunkCounts { draws: 7, dispatches: 3 };
            panic!("interrupted translation");
        });
        assert!(unwound.is_err());
        let (draws, dispatches) = super::super::take_counts();
        assert!(draws >= 7 && dispatches >= 3);

        let barrier = std::sync::Barrier::new(4);
        std::thread::scope(|scope| {
            for _ in 0..4 {
                scope.spawn(|| {
                    let mut front_list = closed_list();
                    front_list.thin.get_mut().unwrap().begin(0, std::ptr::null());
                    let front_this: This = (&raw mut *front_list).cast_const().cast();
                    super::draw(front_this, 3, 1, 0, 0);
                    super::draw_indexed(front_this, 6, 1, 0, 0, 0);
                    super::dispatch_mesh(front_this, 2, 1, 1);
                    super::dispatch(front_this, 4, 1, 1);
                    super::dispatch_x(front_this, 64, 1, 1, super::super::USE_THREAD_DIMENSIONS);
                    let stream = std::mem::take(&mut front_list.thin.get_mut().unwrap().words);

                    let mut back = closed_list();
                    let back_this: This = (&raw mut *back).cast_const().cast();
                    let abandoned = std::sync::atomic::AtomicBool::new(false);

                    barrier.wait();
                    let (calls, closed) = super::translate(back_this, &stream, &abandoned);
                    assert_eq!(calls, 6); // RESET + 3 draws + 2 dispatches
                    assert!(!closed);
                });
            }
        });
        let (draws, dispatches) = super::super::take_counts();
        assert!(draws >= 12, "expected at least 12 sharded draws across 4 threads, got {draws}");
        assert!(dispatches >= 8, "expected at least 8 sharded dispatches across 4 threads, got {dispatches}");
    }

    #[test]
    fn stack_barrier_groups_round_trips_inline_and_spilled_batches() {
        for group_count in [1usize, 4, 8, 12] {
            let mut list = closed_list();
            list.thin.get_mut().unwrap().begin(0, std::ptr::null());
            list.thin.get_mut().unwrap().words.clear();
            let this: This = (&raw mut *list).cast_const().cast();

            let global_recs: Vec<[u32; 4]> = (0..group_count)
                .map(|i| [i as u32, (i as u32) + 1, 0x10, 0x20])
                .collect();
            let groups: Vec<super::Group> = global_recs
                .iter()
                .map(|rec| super::Group {
                    kind: 0, // global barrier (16 bytes)
                    count: 1,
                    records: rec.as_ptr().cast(),
                })
                .collect();
            super::barrier_groups(this, group_count as u32, groups.as_ptr().cast());
            let stream = std::mem::take(&mut list.thin.get_mut().unwrap().words);

            let cmds: Vec<_> = super::commands(&stream).collect();
            assert_eq!(cmds.len(), 1);
            let (op, w) = cmds[0];
            assert_eq!(op, super::BARRIER_GROUPS);
            assert_eq!(w[0], group_count as u64);
            assert_eq!(w[1], 1);
            for k in 0..group_count {
                let head = w[2 + k];
                assert_eq!(head as u32, 0);
                assert_eq!((head >> 32) as u32, 1);
            }

            // Translate on a hostless back list (verifies SmallVec decode without panic/OOB).
            let mut back = closed_list();
            let back_this: This = (&raw mut *back).cast_const().cast();
            let abandoned = std::sync::atomic::AtomicBool::new(false);
            let (calls, closed) = super::translate(back_this, &stream, &abandoned);
            assert_eq!(calls, 1);
            assert!(!closed);
        }
    }
}
