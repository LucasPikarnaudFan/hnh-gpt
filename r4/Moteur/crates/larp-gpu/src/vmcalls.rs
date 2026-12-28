//! Diagnostics: our calls into the system's virtual-memory functions (the
//! write watch, protection changes, queries, reads and writes of our own
//! process) and the phases of a submission they are made in.
//!
//! Under Wine every one of these calls takes the process's one lock over
//! its memory map, which the title's changes of mapping hold across their
//! wineserver requests (2,400 changes a frame while the world streams, 1.9 s
//! a frame "under way" in one run). A call that walks a handful of pages
//! then waits a millisecond or more. What a submission costs is then the
//! number of such calls rather than the bytes copied: in that run the process ran
//! 1.5 s of processor time in a 3.6 s frame. These counters say how much of
//! each phase of a submission is spent in those calls, and how many there
//! are, so that what an engine hook would spare can be counted in calls.
//!
//! Without the `diagnostics` feature [`timed`] is the call alone and the
//! phases are nothing.
//!
//! HNH build, memory team, K0 (14 Dec 2026): with
//! `LARP_HNH_SONDE_COHERENCE=1` (`crate::hnh_sonde`) a build without the
//! feature counts too: [`timed`] times the call (in nanoseconds) and gives
//! it to the probe, the phases are tags that the calls read (no clock read
//! at a phase's change: the steps of a submission enter them some thousands
//! of times a frame), and the counts by phase go out at INFO every 5 s
//! ([`report_info`]; no wall time by phase there: the probe's stages give
//! it). The counts are in nanoseconds in every build.
//!
//! HNH (K0, review of batch 1, P1): in such a build a call's count waits
//! on its thread ([`Waiting`]) and is given to the shared counters with the
//! others in one go ([`flush_here`]): every [`FLUSH_CALLS`] calls, once
//! [`FLUSH_NS`] of calls wait, at the thread's first call after a 5 s line
//! and when a submission ends. No shared atomic is written by every call
//! any more, where the threads of the wide refreshes all wrote the same
//! few; the longest call is read before it is written. A thread that ends
//! leaves out what still waited on it (under `FLUSH_CALLS` calls and
//! `FLUSH_NS`).

/// The calls counted.
#[derive(Clone, Copy)]
#[cfg_attr(not(feature = "diagnostics"), allow(dead_code))]
pub(crate) enum Vm {
    /// `GetWriteWatch` that answered (with or without reset).
    Watch,
    /// `GetWriteWatch` that failed: the range is not write-watched memory
    /// of one reservation (a view, or across reservations).
    WatchFailed,
    /// `VirtualProtect` (guarding, opening).
    Protect,
    /// `VirtualQuery`.
    Query,
    /// `ReadProcessMemory` of our own process.
    Read,
    /// `NtWriteVirtualMemory` / `WriteProcessMemory`.
    Write,
    /// The runtime's changes of mapping (`larp-hle` xmem): mapping a view
    /// into a placeholder (the split before it is [`Vm::Split`]).
    Map,
    /// Taking a view away (back to a placeholder).
    Unmap,
    /// Splitting a placeholder around the range of a view about to be
    /// mapped, that succeeded.
    Split,
    /// A split that failed: the range was one placeholder already, or lay
    /// over several.
    SplitFailed,
    /// A read of title memory in place (`crate::safecopy`): no call into
    /// the system, counted beside the kernel's reads it spares.
    ReadInPlace,
}
const KINDS: usize = 11;
const KIND_NAMES: [&str; KINDS] = [
    "write watch",
    "write watch failing",
    "protect",
    "query",
    "read",
    "write",
    "map (runtime)",
    "unmap (runtime)",
    "placeholder split (runtime)",
    "placeholder split failing (runtime)",
    "read in place (no call)",
];

/// Where a call is made: the phase of a submission on the submitting
/// thread, or anything else.
#[derive(Clone, Copy, PartialEq, Eq)]
#[cfg_attr(not(feature = "diagnostics"), allow(dead_code))]
pub(crate) enum Phase {
    /// Not in a submission (the title's threads, recording, guard faults,
    /// the pass over the heap's views, the submitting thread between
    /// submissions). Never entered: it is where a thread stands at first.
    #[allow(dead_code)]
    Outside,
    /// A submission before its preparing: flights settled, the sweep, slots
    /// made.
    Begin,
    /// The one write-watch asking for the submission (`crate::watch::ask_once`).
    AskOnce,
    /// The lists' deferred steps and the refreshes of host copies (what is
    /// not counted under the phases below).
    Refresh,
    /// Snapshots of ranges shaders may write.
    Snapshot,
    /// Sending changed ranges of card copies up, and settles for it.
    CardBefore,
    /// Waiting for the card.
    Card,
    /// Copying back what shaders wrote, read backs, writes at the bottom of
    /// the pipe.
    Back,
    /// The pass over the view heap's buffers and textures for shaders that
    /// pick them by index (`draw::State::heap_buffers`), on a thread that
    /// records the frame.
    HeapPass,
    /// A submission waiting for the relay thread to land what is in the
    /// air (every settle).
    RelayWait,
    /// The relay thread landing flights: copy-back, read backs,
    /// bottom-of-pipe writes.
    RelayLand,
    /// Inside [`Phase::Refresh`]: the refresh of one copy before ranges of
    /// it are declared written by shaders (`Batch::flush_one` at a
    /// `Step::GpuWrite`), on the submitting thread.
    RefreshOne,
    /// Inside [`Phase::Refresh`]: flushes of fewer than four copies' refreshes
    /// on the submitting
    /// thread, with their write-watch asking.
    RefreshSmall,
    /// Inside [`Phase::Refresh`]: flushes spread over the kept threads (wall
    /// time; the calls are the submitting thread's own jobs), with their
    /// write-watch asking.
    RefreshWide,
    /// Inside [`Phase::Refresh`]: steps of ours (`Step::Run`, `Step::Host`,
    /// `Step::HostRead`), the title's buffer copies and fills done on the
    /// CPU.
    Steps,
    /// Inside [`Phase::Snapshot`]: ranges declared written by shaders
    /// (`Shadow::writing`), as the lists' steps come; [`Phase::Snapshot`]
    /// is then the taking of the snapshots alone.
    Declare,
}
const PHASES: usize = 16;
const PHASE_NAMES: [&str; PHASES] = [
    "outside submissions (all threads)",
    "submission: before preparing",
    "submission: one asking",
    "submission: refreshes and other steps",
    "submission: snapshots",
    "submission: card copies sent up",
    "submission: waiting for the card",
    "submission: copying back",
    "the pass over the heap's views (a recording thread)",
    "submission: waiting for the relay to land flights",
    "the relay thread landing flights",
    "submission: refreshes, of one copy before shader-written ranges of it are declared",
    "submission: refreshes, flushes of fewer than four copies",
    "submission: refreshes, flushes spread over threads",
    "submission: steps of ours, title buffer copies and fills on the CPU",
    "submission: shader-written ranges declared",
];

mod stats {
    use super::{KINDS, PHASES};
    use std::sync::atomic::AtomicU64;
    #[cfg(feature = "diagnostics")]
    use std::sync::atomic::AtomicUsize;
    /// Per phase and kind: calls, nanoseconds, calls of a millisecond or
    /// more, their nanoseconds.
    pub(super) static CALLS: [[[AtomicU64; 4]; KINDS]; PHASES] =
        [const { [const { [const { AtomicU64::new(0) }; 4] }; KINDS] }; PHASES];
    /// Per phase: wall microseconds on the submitting thread (exclusive of
    /// the phases entered inside it).
    #[cfg(feature = "diagnostics")]
    pub(super) static WALL: [AtomicU64; PHASES] = [const { AtomicU64::new(0) }; PHASES];
    /// Per phase: write-watch askings not made because the memory is a
    /// known view.
    pub(super) static SPARED: [AtomicU64; PHASES] = [const { AtomicU64::new(0) }; PHASES];
    /// The runtime's reports of views mapped or unmapped
    /// (`crate::watch::title_memory_remapped`, one per view a change of
    /// mapping takes away or maps): reports, bytes, microseconds of our
    /// bookkeeping in them.
    #[cfg(feature = "diagnostics")]
    pub(super) static REMAPPED: [AtomicU64; 3] = [const { AtomicU64::new(0) }; 3];
    /// The runtime's scattered mappings: calls, pages, runs; pages mapped
    /// where they were shown already; splits not made as the range was a
    /// known placeholder, those mappings failing (`crate::mapping_note`).
    #[cfg(feature = "diagnostics")]
    pub(super) static MAPPINGS: [AtomicU64; 6] = [const { AtomicU64::new(0) }; 6];
    /// Return addresses of the title's direct `XMemMapPhysicalPages`
    /// calls counted apart, claimed in turn (0 free); the title's image.
    #[cfg(feature = "diagnostics")]
    pub(super) static CALLERS: [AtomicUsize; super::CALLERS] = [const { AtomicUsize::new(0) }; super::CALLERS];
    #[cfg(feature = "diagnostics")]
    pub(super) static IMAGE: AtomicUsize = AtomicUsize::new(0);
    /// Changes of mapping by origin (`crate::mapping_change`): scattered
    /// mappings, the title's direct calls from each of `CALLERS`, from
    /// elsewhere. Each: map calls, pages mapped, clear calls, pages cleared.
    #[cfg(feature = "diagnostics")]
    pub(super) static ORIGINS: [[AtomicU64; 4]; super::CALLERS + 2] =
        [const { [const { AtomicU64::new(0) }; 4] }; super::CALLERS + 2];
    /// In `crate::watch::title_memory_remapped`: guarded blocks whose
    /// aliases were released, protection changes that gave aliases write
    /// access back.
    #[cfg(feature = "diagnostics")]
    pub(super) static ALIASES: [AtomicU64; 2] = [const { AtomicU64::new(0) }; 2];
    /// The longest call since the last report, nanoseconds, and its kind.
    pub(super) static LONGEST: [AtomicU64; 2] = [const { AtomicU64::new(0) }; 2];
    /// HNH (K0, P1): the 5 s lines given so far (`super::report_info`); a
    /// thread that sees a new one gives what waits on it at its next call.
    #[cfg(not(feature = "diagnostics"))]
    pub(super) static REPORTS: AtomicU64 = AtomicU64::new(0);
    #[cfg(feature = "diagnostics")]
    thread_local! {
        /// The thread's phase and since when.
        pub(super) static NOW: std::cell::Cell<(u8, Option<std::time::Instant>)> = const { std::cell::Cell::new((0, None)) };
    }
    #[cfg(not(feature = "diagnostics"))]
    thread_local! {
        /// The thread's phase (HNH, the probe on: a tag, no clock).
        pub(super) static PHASE: std::cell::Cell<u8> = const { std::cell::Cell::new(0) };
    }
}

/// The phase this thread is in.
#[inline]
fn phase_now() -> usize {
    #[cfg(feature = "diagnostics")]
    {
        stats::NOW.with(|n| n.get().0) as usize
    }
    #[cfg(not(feature = "diagnostics"))]
    {
        stats::PHASE.with(std::cell::Cell::get) as usize
    }
}

/// HNH (K0, P1): a thread's counts are given after this many calls...
#[cfg(not(feature = "diagnostics"))]
const FLUSH_CALLS: u32 = 64;
/// ...or once the calls waiting took this long (ns): a frame's line
/// (`crate::hnh_sonde::frame`) misses at most this much of a thread's calls
/// outside submissions.
#[cfg(not(feature = "diagnostics"))]
const FLUSH_NS: u64 = 100_000;
#[cfg(not(feature = "diagnostics"))]
const _: () = assert!(PHASES <= 32);

/// HNH (K0, P1): the calls counted on a thread and not given yet, by phase
/// and kind (calls, nanoseconds); the calls of a millisecond or more and the
/// longest call go to the shared counters at once (they are few).
#[cfg(not(feature = "diagnostics"))]
struct Waiting {
    calls: [[[std::cell::Cell<u64>; 2]; KINDS]; PHASES],
    /// The phases with calls waiting (bit `p`).
    phases: std::cell::Cell<u32>,
    /// Calls waiting, and their nanoseconds.
    n: std::cell::Cell<u32>,
    ns: std::cell::Cell<u64>,
    /// The 5 s lines (`stats::REPORTS`) at the last giving.
    seen: std::cell::Cell<u64>,
}

#[cfg(not(feature = "diagnostics"))]
impl Waiting {
    const fn new() -> Self {
        use std::cell::Cell;
        Self {
            calls: [const { [const { [const { Cell::new(0) }; 2] }; KINDS] }; PHASES],
            phases: Cell::new(0),
            n: Cell::new(0),
            ns: Cell::new(0),
            seen: Cell::new(0),
        }
    }

    /// A call of kind `k` in phase `p` that took `ns` waits; whether it is
    /// time to give what waits (`reports`: the 5 s lines so far).
    fn add(&self, p: usize, k: usize, ns: u64, reports: u64) -> bool {
        let c = &self.calls[p][k];
        c[0].set(c[0].get().wrapping_add(1));
        c[1].set(c[1].get().wrapping_add(ns));
        self.phases.set(self.phases.get() | 1 << p);
        let n = self.n.get() + 1;
        self.n.set(n);
        let waited = self.ns.get().saturating_add(ns);
        self.ns.set(waited);
        n >= FLUSH_CALLS || waited >= FLUSH_NS || reports != self.seen.get()
    }

    /// Gives what waits, each phase and kind once (`give(phase, kind,
    /// calls, ns)`), and starts again; `reports`: the 5 s lines so far.
    fn drain(&self, reports: u64, mut give: impl FnMut(usize, usize, u64, u64)) {
        let mut phases = self.phases.replace(0);
        while phases != 0 {
            let p = phases.trailing_zeros() as usize;
            phases &= phases - 1;
            for (k, c) in self.calls[p].iter().enumerate() {
                let n = c[0].replace(0);
                let ns = c[1].replace(0);
                if n != 0 {
                    give(p, k, n, ns);
                }
            }
        }
        self.n.set(0);
        self.ns.set(0);
        self.seen.set(reports);
    }
}

#[cfg(not(feature = "diagnostics"))]
thread_local! {
    static WAITING: Waiting = const { Waiting::new() };
}

/// HNH (K0, P1): gives the counts waiting on this thread to the shared ones,
/// and the probe's calls outside submissions with them
/// (`crate::hnh_sonde::flush_out`).
#[cfg(not(feature = "diagnostics"))]
pub(crate) fn flush_here() {
    use std::sync::atomic::Ordering::Relaxed;
    let reports = stats::REPORTS.load(Relaxed);
    WAITING.with(|w| {
        w.drain(reports, |p, k, n, ns| {
            let c = &stats::CALLS[p][k];
            c[0].fetch_add(n, Relaxed);
            c[1].fetch_add(ns, Relaxed);
        })
    });
    crate::hnh_sonde::flush_out();
}

/// `f`, a call of kind `kind(&result)`, timed and counted in the thread's
/// phase (HNH: without the `diagnostics` feature, only with the probe on).
#[inline]
pub(crate) fn timed<T>(f: impl FnOnce() -> T, kind: impl FnOnce(&T) -> Vm) -> T {
    #[cfg(not(feature = "diagnostics"))]
    if !crate::hnh_sonde::on() {
        // HNH (23 Dec 2026): in a window of the critical-path probe, a line of its own.
        return crate::hnh_chemin::systeme(f, |r| kind(r) as u64);
    }
    let started = std::time::Instant::now();
    let r = f();
    let ns = started.elapsed().as_nanos().min(u128::from(u64::MAX)) as u64;
    count(kind(&r), ns);
    r
}

/// A call of kind `k` that took `ns`, in the thread's phase; and to the
/// probe (`crate::hnh_sonde::kernel`) when it is on.
fn count(k: Vm, ns: u64) {
    use std::sync::atomic::Ordering::Relaxed;
    let phase = phase_now();
    let c = &stats::CALLS[phase][k as usize];
    #[cfg(feature = "diagnostics")]
    {
        c[0].fetch_add(1, Relaxed);
        c[1].fetch_add(ns, Relaxed);
    }
    // HNH (K0, P1): on this thread until it gives them ([`flush_here`]).
    #[cfg(not(feature = "diagnostics"))]
    let due = WAITING.with(|w| w.add(phase, k as usize, ns, stats::REPORTS.load(Relaxed)));
    if ns >= 1_000_000 {
        c[2].fetch_add(1, Relaxed);
        c[3].fetch_add(ns, Relaxed);
    }
    // (HNH, K0, P1: read first; only a longer call writes the shared line.)
    if ns > stats::LONGEST[0].load(Relaxed) && stats::LONGEST[0].fetch_max(ns, Relaxed) < ns {
        stats::LONGEST[1].store(k as u64, Relaxed);
    }
    #[cfg(not(feature = "diagnostics"))]
    if due {
        flush_here();
    }
    if crate::hnh_sonde::on() {
        use crate::hnh_sonde::{Call, Doing};
        let call = match k {
            Vm::Watch | Vm::WatchFailed => Call::Watch,
            Vm::Protect | Vm::Query => Call::Guard,
            // A read in place is no call into the system.
            Vm::ReadInPlace => return,
            _ => Call::Other,
        };
        let doing = if phase == Phase::RefreshOne as usize
            || phase == Phase::RefreshSmall as usize
            || phase == Phase::RefreshWide as usize
        {
            Doing::Refresh
        } else if phase == Phase::Declare as usize {
            Doing::Declare
        } else {
            Doing::Other
        };
        crate::hnh_sonde::kernel(call, doing, ns);
    }
}

/// A read of title memory in place (`crate::safecopy::read`), as
/// [`timed`] with [`Vm::ReadInPlace`] in the diagnostics build. HNH: the
/// read alone otherwise, the probe on or not: no call into the system, and
/// some thousands a frame, where two clock reads each would cost more than
/// the probe may.
#[inline]
pub(crate) fn in_place<T>(f: impl FnOnce() -> T) -> T {
    #[cfg(feature = "diagnostics")]
    {
        timed(f, |_| Vm::ReadInPlace)
    }
    #[cfg(not(feature = "diagnostics"))]
    {
        f()
    }
}

/// A write-watch asking was not made: the memory is a known view
/// (`crate::watch::known_view`).
#[inline]
pub(crate) fn spared() {
    #[cfg(not(feature = "diagnostics"))]
    if !crate::hnh_sonde::on() {
        return;
    }
    stats::SPARED[phase_now()].fetch_add(1, std::sync::atomic::Ordering::Relaxed);
}

/// Counts a view of `len` bytes mapped or unmapped by the runtime, and the
/// time of our bookkeeping for it (until the result is dropped).
#[cfg(feature = "diagnostics")]
pub(crate) fn remapped(len: usize) -> impl Drop {
    struct Counted(std::time::Instant);
    impl Drop for Counted {
        fn drop(&mut self) {
            stats::REMAPPED[2].fetch_add(self.0.elapsed().as_micros() as u64, std::sync::atomic::Ordering::Relaxed);
        }
    }
    use std::sync::atomic::Ordering::Relaxed;
    stats::REMAPPED[0].fetch_add(1, Relaxed);
    stats::REMAPPED[1].fetch_add(len as u64, Relaxed);
    Counted(std::time::Instant::now())
}

/// [`crate::mapping_note`].
#[cfg(feature = "diagnostics")]
pub(crate) fn mapping_note(what: usize, n: u64) {
    if let Some(c) = stats::MAPPINGS.get(what) {
        c.fetch_add(n, std::sync::atomic::Ordering::Relaxed);
    }
}

/// How many return addresses of the title's direct `XMemMapPhysicalPages`
/// calls are counted apart; the others are counted together.
#[cfg(feature = "diagnostics")]
const CALLERS: usize = 4;

/// [`crate::mapping_change`].
#[cfg(feature = "diagnostics")]
pub(crate) fn mapping_change(origin: crate::MappingOrigin, map: bool, pages: u64) {
    use std::sync::atomic::Ordering::Relaxed;
    let o = match origin {
        crate::MappingOrigin::Scatter => 0,
        crate::MappingOrigin::Title { at, image } => {
            stats::IMAGE.store(image, Relaxed);
            // The first `CALLERS` addresses seen keep a slot each.
            let slot = (at != 0)
                .then(|| {
                    stats::CALLERS.iter().position(|c| match c.compare_exchange(0, at, Relaxed, Relaxed) {
                        Ok(_) => true,
                        Err(held) => held == at,
                    })
                })
                .flatten();
            1 + slot.unwrap_or(CALLERS)
        }
    };
    let c = &stats::ORIGINS[o];
    let i = if map { 0 } else { 2 };
    c[i].fetch_add(1, Relaxed);
    c[i + 1].fetch_add(pages, Relaxed);
}

/// In `crate::watch::title_memory_remapped`: a guarded block's aliases
/// released, `opened` of them given write access back.
#[cfg(feature = "diagnostics")]
pub(crate) fn aliases_released(opened: usize) {
    use std::sync::atomic::Ordering::Relaxed;
    stats::ALIASES[0].fetch_add(1, Relaxed);
    stats::ALIASES[1].fetch_add(opened as u64, Relaxed);
}

/// The phase entered by [`enter`]; the one before it again when dropped
/// ([`NOTHING`]: none to restore, the probe off in a build without
/// `diagnostics`).
pub(crate) struct Entered(u8);

/// An [`Entered`] that restores nothing.
#[cfg(not(feature = "diagnostics"))]
const NOTHING: u8 = u8::MAX;

/// The thread's phase becomes `p` (a tag, no clock); the one it was in.
#[cfg(not(feature = "diagnostics"))]
fn tag(p: u8) -> u8 {
    stats::PHASE.with(|c| c.replace(p))
}

#[cfg(feature = "diagnostics")]
fn switch_to(p: u8) -> u8 {
    use std::sync::atomic::Ordering::Relaxed;
    let now = std::time::Instant::now();
    stats::NOW.with(|n| {
        let (was, since) = n.get();
        if let Some(since) = since
            && was != 0
        {
            stats::WALL[was as usize].fetch_add((now - since).as_micros() as u64, Relaxed);
        }
        n.set((p, Some(now)));
        was
    })
}

/// The submitting thread enters phase `p` until the result is dropped.
#[inline]
pub(crate) fn enter(p: Phase) -> Entered {
    #[cfg(feature = "diagnostics")]
    {
        Entered(switch_to(p as u8))
    }
    #[cfg(not(feature = "diagnostics"))]
    {
        if crate::hnh_sonde::on() { Entered(tag(p as u8)) } else { Entered(NOTHING) }
    }
}

/// The submitting thread goes on to phase `p` (in place of the one it is in).
#[inline]
pub(crate) fn set(p: Phase) {
    #[cfg(feature = "diagnostics")]
    switch_to(p as u8);
    #[cfg(not(feature = "diagnostics"))]
    if crate::hnh_sonde::on() {
        tag(p as u8);
    }
}

impl Drop for Entered {
    fn drop(&mut self) {
        #[cfg(feature = "diagnostics")]
        switch_to(self.0);
        #[cfg(not(feature = "diagnostics"))]
        if self.0 != NOTHING {
            tag(self.0);
        }
    }
}

/// The report, with the copy statistics.
#[cfg(feature = "diagnostics")]
pub(crate) fn report(frames: f64) {
    #[cfg(feature = "diagnostics")]
    crate::watch::calls::report(frames);
    use std::sync::atomic::Ordering::Relaxed;
    let per = |v: u64| v as f64 / frames;
    let mut all = [0u64; 4];
    for (p, name) in PHASE_NAMES.iter().enumerate() {
        let wall = stats::WALL[p].swap(0, Relaxed);
        let spared = stats::SPARED[p].swap(0, Relaxed);
        let mut text = Vec::new();
        let mut inside = 0;
        // (HNH: the calls in nanoseconds, the phases' wall in microseconds.)
        for (k, kind) in KIND_NAMES.iter().enumerate() {
            let [n, ns, slow, slow_ns] = [0, 1, 2, 3].map(|i| stats::CALLS[p][k][i].swap(0, Relaxed));
            if n == 0 {
                continue;
            }
            inside += ns;
            for (a, v) in all.iter_mut().zip([n, ns, slow, slow_ns]) {
                *a += v;
            }
            text.push(format!(
                "{kind} {:.0} calls {:.1} ms ({:.1} of a ms or more, {:.1} ms)",
                per(n),
                per(ns) / 1e6,
                per(slow),
                per(slow_ns) / 1e6
            ));
        }
        if spared > 0 {
            text.push(format!("write-watch askings spared as known views {:.0}", per(spared)));
        }
        if wall == 0 && text.is_empty() {
            continue;
        }
        tracing::debug!(
            "  memory-map calls per frame, {name}: {} {:.1} ms in the calls; {}",
            if p == 0 { "(no wall time counted),".to_owned() } else { format!("{:.1} ms on the submitting thread,", per(wall) / 1e3) },
            per(inside) / 1e6,
            if text.is_empty() { "none".to_owned() } else { text.join(", ") }
        );
    }
    let [views, bytes, us] = [0, 1, 2].map(|i| stats::REMAPPED[i].swap(0, Relaxed));
    tracing::debug!(
        "  views mapped or unmapped by the runtime per frame: {:.0} ({:.1} MB), our bookkeeping in them {:.1} ms \
         (with \"changes of title memory's mapping\": views per change)",
        per(views),
        per(bytes) / 1e6,
        per(us) / 1e3
    );
    let [scatters, pages, runs, same, known, known_failed] =
        [0, 1, 2, 3, 4, 5].map(|i| stats::MAPPINGS[i].swap(0, Relaxed));
    tracing::debug!(
        "  the runtime's mappings per frame: {:.0} scattered mappings of {:.0} pages in {:.0} runs of addresses that \
         follow one another (a run goes to the system as one change); {:.0} pages mapped where they were shown \
         already (left as they are)",
        per(scatters),
        per(pages),
        per(runs),
        per(same)
    );
    tracing::debug!(
        "  placeholder splits per frame: {:.0} not made because the range was known to be exactly one placeholder \
         (the view mapped with no split: one call, not two); {:.0} of those mappings failed all the same and were \
         split and mapped again (a wrong belief; expected near 0); the splits made are \"placeholder split \
         (runtime)\" above, \"failing\" where the range was one placeholder already or lay over several",
        per(known),
        per(known_failed)
    );
    let image = stats::IMAGE.load(Relaxed);
    let callers = stats::CALLERS.each_ref().map(|c| c.load(Relaxed));
    for (o, c) in stats::ORIGINS.iter().enumerate() {
        let [maps, mapped, clears, cleared] = [0, 1, 2, 3].map(|i| c[i].swap(0, Relaxed));
        if maps + clears == 0 {
            continue;
        }
        let from = match o {
            0 => "XMemMapPhysicalPages called by XMemMapPhysicalPagesScatter (one call per page)".to_owned(),
            _ => match callers.get(o - 1) {
                Some(&at) if image != 0 && at >= image => {
                    format!("XMemMapPhysicalPages called by the title, returning to title+{:#x}", at - image)
                }
                Some(&at) => format!("XMemMapPhysicalPages called by the title, returning to {at:#x}"),
                None => format!("XMemMapPhysicalPages called by the title from other places (past the first {CALLERS})"),
            },
        };
        tracing::debug!(
            "  changes of title memory's mapping per frame, from {from}: {:.0} calls mapping {:.0} pages, {:.0} calls \
             clearing {:.0} pages",
            per(maps),
            per(mapped),
            per(clears),
            per(cleared)
        );
    }
    let [released, opened] = [0, 1].map(|i| stats::ALIASES[i].swap(0, Relaxed));
    tracing::debug!(
        "  guards given up because the runtime remapped title memory (title_memory_remapped) per frame: {:.0} guarded \
         blocks whose aliases were released (release_aliases), {:.0} protection changes giving those aliases write \
         access back",
        per(released),
        per(opened)
    );
    let longest = stats::LONGEST[0].swap(0, Relaxed);
    let kind = KIND_NAMES.get(stats::LONGEST[1].load(Relaxed) as usize).copied().unwrap_or("?");
    tracing::debug!(
        "  memory-map calls per frame, all: {:.0} calls {:.1} ms, {:.1} of a ms or more ({:.1} ms); the longest {:.1} ms ({kind})",
        per(all[0]),
        per(all[1]) / 1e6,
        per(all[2]),
        per(all[3]) / 1e6,
        longest as f64 / 1e6
    );
}

/// HNH (K0): the counts by phase over `frames` frames, at INFO, in a build
/// without `diagnostics` with `LARP_HNH_SONDE_COHERENCE=1`
/// (`crate::hnh_sonde::report`, every 5 s). The calls only: a phase's wall
/// time is not counted in such a build (the probe's stages give it).
#[cfg(not(feature = "diagnostics"))]
pub(crate) fn report_info(frames: f64) {
    use std::sync::atomic::Ordering::Relaxed;
    // (HNH, K0, P1: the other threads give what waits on them at their next
    // call; this one now.)
    stats::REPORTS.fetch_add(1, Relaxed);
    flush_here();
    let per = |v: u64| v as f64 / frames;
    let mut all = [0u64; 4];
    for (p, name) in PHASE_NAMES.iter().enumerate() {
        let spared = stats::SPARED[p].swap(0, Relaxed);
        let mut text = Vec::new();
        let mut inside = 0;
        for (k, kind) in KIND_NAMES.iter().enumerate() {
            let [n, ns, slow, slow_ns] = [0, 1, 2, 3].map(|i| stats::CALLS[p][k][i].swap(0, Relaxed));
            if n == 0 {
                continue;
            }
            inside += ns;
            for (a, v) in all.iter_mut().zip([n, ns, slow, slow_ns]) {
                *a += v;
            }
            text.push(format!(
                "{kind} {:.0} calls {:.2} ms ({:.1} of a ms or more, {:.1} ms)",
                per(n),
                per(ns) / 1e6,
                per(slow),
                per(slow_ns) / 1e6
            ));
        }
        if spared > 0 {
            text.push(format!("write-watch askings spared as known views {:.0}", per(spared)));
        }
        if text.is_empty() {
            continue;
        }
        tracing::info!("  memory-map calls per frame, {name}: {:.2} ms in the calls; {}", per(inside) / 1e6, text.join(", "));
    }
    let longest = stats::LONGEST[0].swap(0, Relaxed);
    let kind = KIND_NAMES.get(stats::LONGEST[1].load(Relaxed) as usize).copied().unwrap_or("?");
    tracing::info!(
        "  memory-map calls per frame, all: {:.0} calls {:.2} ms, {:.1} of a ms or more ({:.1} ms); the longest {:.2} ms ({kind})",
        per(all[0]),
        per(all[1]) / 1e6,
        per(all[2]),
        per(all[3]) / 1e6,
        longest as f64 / 1e6
    );
}

#[cfg(all(test, not(feature = "diagnostics")))]
mod tests {
    use super::*;
    use std::sync::atomic::Ordering::Relaxed;

    /// The tests that count into the shared counters, one at a time.
    static SHARED: std::sync::Mutex<()> = std::sync::Mutex::new(());

    fn shared() -> std::sync::MutexGuard<'static, ()> {
        SHARED.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    /// The shared counts of kind `k` in phase 0 (no phase): calls, ns, calls
    /// of a millisecond or more, their ns.
    fn counted(k: Vm) -> [u64; 4] {
        std::array::from_fn(|i| stats::CALLS[0][k as usize][i].load(Relaxed))
    }

    fn given(w: &Waiting, reports: u64) -> Vec<(usize, usize, u64, u64)> {
        let mut v = Vec::new();
        w.drain(reports, |p, k, n, ns| v.push((p, k, n, ns)));
        v
    }

    #[test]
    fn hnh_waiting_gives_after_64_calls() {
        let w = Waiting::new();
        let k = Vm::Watch as usize;
        for i in 1..FLUSH_CALLS {
            assert!(!w.add(0, k, 10, 0), "call {i}");
        }
        assert!(w.add(0, k, 10, 0));
        let all = u64::from(FLUSH_CALLS);
        assert_eq!(given(&w, 0), [(0, k, all, 10 * all)]);
        // Started again: nothing waits.
        assert!(!w.add(0, k, 10, 0));
    }

    #[test]
    fn hnh_waiting_gives_after_0_1_ms() {
        let w = Waiting::new();
        let k = Vm::Protect as usize;
        assert!(!w.add(1, k, FLUSH_NS - 1, 0));
        assert!(w.add(1, k, 1, 0));
        assert_eq!(given(&w, 0), [(1, k, 2, FLUSH_NS)]);
        // One long call is given at once.
        assert!(w.add(1, k, FLUSH_NS, 0));
    }

    #[test]
    fn hnh_waiting_gives_after_a_5_s_line() {
        let w = Waiting::new();
        let k = Vm::Query as usize;
        assert!(!w.add(2, k, 5, 0));
        // A 5 s line was given since: the next call gives what waits.
        assert!(w.add(2, k, 5, 1));
        assert_eq!(given(&w, 1), [(2, k, 2, 10)]);
        assert!(!w.add(2, k, 5, 1));
    }

    #[test]
    fn hnh_waiting_gives_each_phase_and_kind_once() {
        let w = Waiting::new();
        let last = PHASES - 1;
        for _ in 0..3 {
            assert!(!w.add(last, KINDS - 1, 7, 0));
            assert!(!w.add(0, 1, 2, 0));
            assert!(!w.add(3, 0, 1, 0));
        }
        assert_eq!(given(&w, 0), [(0, 1, 3, 6), (3, 0, 3, 3), (last, KINDS - 1, 3, 21)]);
        assert!(given(&w, 0).is_empty());
    }

    #[test]
    fn hnh_many_threads_count_every_call() {
        let _one = shared();
        let before = counted(Vm::Read);
        let (threads, each) = (8u64, 10_000u64);
        std::thread::scope(|s| {
            for t in 0..threads {
                s.spawn(move || {
                    for i in 0..each {
                        count(Vm::Read, 1 + (t + i) % 7);
                    }
                    // (A thread that ends leaves out what still waits on it.)
                    flush_here();
                });
            }
        });
        let after = counted(Vm::Read);
        let ns: u64 = (0..threads).map(|t| (0..each).map(|i| 1 + (t + i) % 7).sum::<u64>()).sum();
        assert_eq!(after[0] - before[0], threads * each);
        assert_eq!(after[1] - before[1], ns);
        assert_eq!(after[2] - before[2], 0);
    }

    #[test]
    fn hnh_a_long_call_is_counted_at_once() {
        let _one = shared();
        let before = counted(Vm::Unmap);
        std::thread::spawn(|| count(Vm::Unmap, 7_000_000)).join().unwrap();
        let after = counted(Vm::Unmap);
        // Given at once (over `FLUSH_NS`), and a call of a millisecond or more.
        let d: [u64; 4] = std::array::from_fn(|i| after[i] - before[i]);
        assert_eq!(d, [1, 7_000_000, 1, 7_000_000]);
        let longest = stats::LONGEST[0].load(Relaxed);
        assert!(longest >= 7_000_000);
        if longest == 7_000_000 {
            assert_eq!(stats::LONGEST[1].load(Relaxed), Vm::Unmap as u64);
        }
    }

    #[test]
    fn hnh_a_5_s_line_has_threads_give_at_their_next_call() {
        let _one = shared();
        let before = counted(Vm::Map);
        let (go, wait) = std::sync::mpsc::channel::<()>();
        let (done, waited) = std::sync::mpsc::channel::<()>();
        let t = std::thread::spawn(move || {
            // (The 5 s lines of earlier tests, seen.)
            flush_here();
            for _ in 0..3 {
                count(Vm::Map, 10);
            }
            done.send(()).unwrap();
            wait.recv().unwrap();
            count(Vm::Map, 10);
            done.send(()).unwrap();
        });
        waited.recv().unwrap();
        // Three calls wait on the thread.
        assert_eq!(counted(Vm::Map)[0] - before[0], 0);
        stats::REPORTS.fetch_add(1, Relaxed);
        go.send(()).unwrap();
        waited.recv().unwrap();
        assert_eq!(counted(Vm::Map)[..2], [before[0] + 4, before[1] + 40]);
        t.join().unwrap();
    }
}
