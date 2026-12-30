//! HNH build, memory team, K0 (14 Dec 2026): `LARP_HNH_SONDE_COHERENCE`, the
//! coherence probe, off by default. Off, nothing here runs but one load of a
//! static per call site, and this build does what `hnh-vodka-071` does.
//!
//! **Why.** At the same draw count a slow frame (the worst 1 %) prepares
//! about 9.5 ms longer than a normal one, even with no disk reads, and the
//! frame line names only 1.7 to 2.0 ms of it (the fed heap's wait,
//! `heapfeed_ms`). The rest has no counter in a release build: the
//! write-watch askings, the guarded blocks, the refreshes of host copies,
//! the ranges declared written by shaders, the waits for writes in place.
//! Their counters (`crate::vmcalls`) were the diagnostics build's alone.
//!
//! **What, with the switch on.**
//! - The stages of every submission on the thread that prepares it, from
//!   the stage points of `crate::submitzones` (the profiler's), plus two
//!   marks in `Host::submit`, where the preparation starts and where it
//!   ends. A stage's time is its wall time on that thread, without the
//!   settles of flights ([`settled`]) and the waits for writes in place
//!   ([`direct_waited`]), which have their own sums, as `prep_ms` leaves
//!   the settles out.
//! - Each kernel call of `crate::vmcalls::timed`, in nanoseconds, by where
//!   it falls (a stage of the preparation, elsewhere in a submission, or
//!   outside submissions: the title's threads, the refresh workers).
//! - The refreshes of host copies (wall time on the preparing thread, from
//!   the timers the preparing already has), our CPU steps (copies, fills,
//!   runs; their timers too), and the ranges declared written by shaders
//!   (two clock reads each, some hundreds a frame).
//! - Per frame (swapped at each present, [`frame`]) for the hitch line, and
//!   over 5 s ([`report`]) for the INFO lines.
//!
//! The hot path stays as it is: no allocation, no lock; a clock read only
//! at a stage's bounds (a few per list of a submission), around kernel
//! calls and declarations; the per-step phases of `crate::vmcalls` are tags
//! that the kernel calls read, with no clock read.
//!
//! **Coherence** (`coherence_ms`), its parts in the preparation:
//! - `coh_watch`: the asking stage, less its guard calls, plus the
//!   write-watch calls elsewhere in the preparation;
//! - `coh_guard`: the protection changes and queries of the guarded blocks;
//! - `coh_mirror`: the refreshes of host copies (with their reads of title
//!   memory; a wide refresh's wall, its workers' calls inside), less the
//!   write-watch and guard calls in them, plus the card stage (copies in
//!   the card's memory sent up, `declared_writes`), less those calls there;
//! - `coh_gather`: the steps stage less its refreshes, our CPU steps, its
//!   declarations and its write-watch and guard calls: the gathering of
//!   twenty thousand refreshes a frame, step by step;
//! - `coh_declare`: the ranges declared written by shaders (and closed to
//!   refreshes), less their calls, plus the snapshots stage, less its;
//! - `coh_direct`: the cut's waits for writes in place
//!   (`crate::heapfeed::cut`), which also count in `heapfeed_ms` while the
//!   probe is on.
//!
//! **Values.** Unset, empty, `0`, `off`, `false`, `no`: off. `1`, `on`,
//! `true`, `yes`: on. Anything else warns and is off. In
//! `RUNTIME_ONLY_PREFIXES` (`LARP_HNH_`): no pipeline is described anew.

use std::cell::Cell;
use std::sync::atomic::{AtomicU8, AtomicU64, Ordering::Relaxed};
use std::time::{Duration, Instant};

/// The switch.
const SWITCH: &str = "LARP_HNH_SONDE_COHERENCE";

/// 0 not read yet, 1 off, 2 on.
static STATE: AtomicU8 = AtomicU8::new(0);

/// Whether the probe is on (the switch, read once).
#[inline]
pub(crate) fn on() -> bool {
    match STATE.load(Relaxed) {
        2 => true,
        1 => false,
        _ => read(),
    }
}

/// Whether the switch's value turns the probe on; `None` for a value that
/// is neither an on word nor an off word.
fn parse(raw: Option<&str>) -> Option<bool> {
    let Some(raw) = raw else { return Some(false) };
    match raw.trim().to_ascii_lowercase().as_str() {
        "" | "0" | "off" | "false" | "no" => Some(false),
        "1" | "on" | "true" | "yes" => Some(true),
        _ => None,
    }
}

#[cold]
fn read() -> bool {
    let raw = std::env::var(SWITCH).ok();
    let on = match parse(raw.as_deref()) {
        Some(on) => on,
        None => {
            tracing::warn!(value = raw.as_deref().unwrap_or(""), "{SWITCH}: expected 1, on, true, yes, 0, off, false or no; off");
            false
        }
    };
    if STATE.compare_exchange(0, if on { 2 } else { 1 }, Relaxed, Relaxed).is_ok() && on {
        tracing::info!(
            "coherence probe (HNH K0, {SWITCH}=1): on; the hitch line gains vm_calls, vm_ms, coherence_ms and its \
             parts (coh_*), the stages of the preparation (p_*); heapfeed_ms counts the waits for writes in place too"
        );
    }
    STATE.load(Relaxed) == 2
}

/// The stages of a submission, in their order (S1).
pub(crate) mod stage {
    /// Waiting for the submission lock (`crate::submitzones::submission`).
    pub(crate) const LOCK: u8 = 0;
    pub(crate) const PLAN: u8 = 1;
    pub(crate) const BLOCKED: u8 = 2;
    pub(crate) const SWEEP: u8 = 3;
    pub(crate) const BEGIN: u8 = 4;
    /// From the preparation's start (`started` in `Host::submit`): the
    /// sends before the asking, and the small sends and the fed heap's.
    pub(crate) const SENDS: u8 = 5;
    pub(crate) const ASK: u8 = 6;
    pub(crate) const STEPS: u8 = 7;
    pub(crate) const PRELUDES: u8 = 8;
    pub(crate) const FLUSH: u8 = 9;
    pub(crate) const SNAPSHOTS: u8 = 10;
    pub(crate) const PIECES: u8 = 11;
    pub(crate) const TEXTURES: u8 = 12;
    pub(crate) const CARD: u8 = 13;
    /// From the preparation's end (`prepared`): the flight's touch.
    pub(crate) const TOUCH: u8 = 14;
    pub(crate) const EXECUTE: u8 = 15;
    pub(crate) const AFTER: u8 = 16;
    pub(crate) const SYNC: u8 = 17;
    pub(crate) const COUNT: usize = 18;
    /// No submission on this thread.
    pub(crate) const NONE: u8 = 0xff;
    /// The guard of a place that is not a submission, or the probe off.
    pub(crate) const OFF: u8 = 0xfe;
    /// The names on the 5 s line and in the hitch line (`p_<name>_ms`).
    pub(super) const NAMES: [&str; COUNT] = [
        "lock", "plan", "blocked", "sweep", "begin", "sends", "ask", "steps", "preludes", "flush", "snapshots",
        "pieces", "textures", "card", "touch", "execute", "after", "sync",
    ];
}
use stage::{ASK, CARD, NONE, OFF, SNAPSHOTS, STEPS};

/// Whether a stage is in the preparation (`prep_ms`).
fn preparing(s: u8) -> bool {
    (stage::SENDS..=stage::CARD).contains(&s)
}

// Per-frame sums, in nanoseconds unless a count. The stages are 0..18.
const SETTLE: usize = stage::COUNT;
const CUT: usize = SETTLE + 1;
const REFRESH: usize = CUT + 1;
const REFRESH_STEPS: usize = REFRESH + 1;
const CPU_STEPS: usize = REFRESH_STEPS + 1;
const DECLARED: usize = CPU_STEPS + 1;
const K_PREP_N: usize = DECLARED + 1;
const K_PREP: usize = K_PREP_N + 1;
const K_SUB_N: usize = K_PREP + 1;
const K_SUB: usize = K_SUB_N + 1;
const K_OUT_N: usize = K_SUB + 1;
const K_OUT: usize = K_OUT_N + 1;
const W_N: usize = K_OUT + 1;
const W: usize = W_N + 1;
const G_N: usize = W + 1;
const G: usize = G_N + 1;
const WG_ASK: usize = G + 1;
const G_ASK: usize = WG_ASK + 1;
const WG_REFRESH: usize = G_ASK + 1;
const WG_DECLARE: usize = WG_REFRESH + 1;
const WG_STEPS: usize = WG_DECLARE + 1;
const WG_SNAP: usize = WG_STEPS + 1;
const WG_CARD: usize = WG_SNAP + 1;
const SUBMISSIONS: usize = WG_CARD + 1;
const SLOTS: usize = SUBMISSIONS + 1;

/// This frame's sums (swapped at each present).
static NOW: [AtomicU64; SLOTS] = [const { AtomicU64::new(0) }; SLOTS];
/// The sums since the last 5 s lines, and their frames.
static TOTAL: [AtomicU64; SLOTS] = [const { AtomicU64::new(0) }; SLOTS];
static TOTAL_FRAMES: AtomicU64 = AtomicU64::new(0);

/// Adds to this frame's sums (a thread outside submissions).
#[inline]
fn add(slot: usize, v: u64) {
    if v != 0 {
        NOW[slot].fetch_add(v, Relaxed);
    }
}

/// Adds to this thread's sums of its submission, given to the frame's when
/// the submission ends ([`submission_ends`]): no atomic in the hot path.
#[inline]
fn add_here(slot: usize, v: u64) {
    LOCAL.with(|l| l[slot].set(l[slot].get().wrapping_add(v)));
}

/// This thread's sums of its submission, to the frame's.
fn flush() {
    LOCAL.with(|l| {
        for (c, n) in l.iter().zip(&NOW) {
            let v = c.replace(0);
            if v != 0 {
                n.fetch_add(v, Relaxed);
            }
        }
    });
}

/// A kernel call outside submissions ([`kernel`]): HNH (K0, review of batch
/// 1, P1) on this thread until [`flush_out`] in a build without
/// `diagnostics`, not two shared atomics a call; to the frame's sums at once
/// otherwise.
#[inline]
fn out(slot: usize, v: u64) {
    #[cfg(not(feature = "diagnostics"))]
    add_here(slot, v);
    #[cfg(feature = "diagnostics")]
    add(slot, v);
}

/// `crate::vmcalls::flush_here` (every 64 calls of the thread, once 0.1 ms
/// of them wait, after a 5 s line, at a submission's end): this thread's
/// kernel calls outside submissions, to the frame's sums.
#[cfg(not(feature = "diagnostics"))]
pub(crate) fn flush_out() {
    LOCAL.with(|l| {
        for slot in [K_OUT_N, K_OUT] {
            let v = l[slot].replace(0);
            if v != 0 {
                NOW[slot].fetch_add(v, Relaxed);
            }
        }
    });
}

fn ns(d: Duration) -> u64 {
    d.as_nanos().min(u128::from(u64::MAX)) as u64
}

/// Where this thread stands: its stage, since when, and what was carved out
/// of the stage since (settles, waits for writes in place).
#[derive(Clone, Copy)]
struct At {
    stage: u8,
    since: Option<Instant>,
    carved: u64,
}

thread_local! {
    static AT: Cell<At> = const { Cell::new(At { stage: NONE, since: None, carved: 0 }) };
    /// What this thread's preparing has counted elsewhere so far: the
    /// refreshes' wall time and the write-watch and guard calls outside
    /// them (ns). A CPU step leaves out what was counted while it ran
    /// ([`step_mark`], [`cpu_step`]): a copy refreshes the gathered copies
    /// first.
    static COUNTED: Cell<u64> = const { Cell::new(0) };
    /// This thread's sums of the submission it is in ([`add_here`]).
    static LOCAL: [Cell<u64>; SLOTS] = const { [const { Cell::new(0) }; SLOTS] };
}

fn counted(t: u64) {
    COUNTED.with(|c| c.set(c.get().wrapping_add(t)));
}

fn stage_now() -> u8 {
    AT.with(|c| c.get().stage)
}

/// Ends the stage `at` at `now`: its time, less what was carved out of it.
fn close(at: At, now: Instant) {
    if at.stage as usize >= stage::COUNT {
        return;
    }
    if let Some(since) = at.since {
        add_here(at.stage as usize, ns(now.saturating_duration_since(since)).saturating_sub(at.carved));
    }
}

fn switch(next: u8) {
    let now = Instant::now();
    AT.with(|c| {
        close(c.get(), now);
        c.set(At { stage: next, since: Some(now), carved: 0 });
    });
}

/// `crate::submitzones::to`: the submission goes on to `place`'s stage.
#[inline]
pub(crate) fn to(place: crate::submitzones::Place) {
    if !on() {
        return;
    }
    use crate::submitzones::Place as P;
    let next = match place {
        P::Lock => stage::LOCK,
        P::Plan => stage::PLAN,
        P::Blocked => stage::BLOCKED,
        P::Sweep => stage::SWEEP,
        P::Begin => stage::BEGIN,
        P::SmallSend => stage::SENDS,
        P::AskOnce => stage::ASK,
        P::Steps => stage::STEPS,
        P::Preludes => stage::PRELUDES,
        P::Flush => stage::FLUSH,
        P::Snapshots => stage::SNAPSHOTS,
        P::PiecesSend => stage::PIECES,
        P::TextureSend => stage::TEXTURES,
        P::CardBefore => stage::CARD,
        P::Execute => stage::EXECUTE,
        P::After => stage::AFTER,
        P::Sync => stage::SYNC,
        // Places around a submission, not its stages.
        _ => return,
    };
    if stage_now() != NONE {
        switch(next);
    }
}

/// `Host::submit`: a mark of ours, [`stage::SENDS`] where the preparation
/// starts, [`stage::TOUCH`] where it ends.
#[inline]
pub(crate) fn mark(next: u8) {
    if on() && stage_now() != NONE {
        switch(next);
    }
}

/// `crate::submitzones::submission`: a submission begins on this thread, in
/// its lock stage. The stage it interrupts (a submission made inside
/// another), to give [`submission_ends`]; [`stage::OFF`] with the probe off.
#[inline]
pub(crate) fn submission_begins() -> u8 {
    if !on() {
        return OFF;
    }
    add(SUBMISSIONS, 1);
    let now = Instant::now();
    AT.with(|c| {
        let was = c.get();
        close(was, now);
        c.set(At { stage: stage::LOCK, since: Some(now), carved: 0 });
        was.stage
    })
}

/// The submission begun with [`submission_begins`] ends; `outer` goes on.
#[inline]
pub(crate) fn submission_ends(outer: u8) {
    if outer == OFF {
        return;
    }
    let now = Instant::now();
    AT.with(|c| {
        close(c.get(), now);
        c.set(At { stage: outer, since: (outer != NONE).then_some(now), carved: 0 });
    });
    flush();
    // HNH (K0, P1): and the kernel calls' counts waiting on this thread.
    #[cfg(not(feature = "diagnostics"))]
    crate::vmcalls::flush_here();
}

/// Carves `took` out of this thread's stage into `slot`.
fn carve(slot: usize, took: Duration) {
    let t = ns(took);
    AT.with(|c| {
        let mut at = c.get();
        if at.stage != NONE {
            at.carved = at.carved.saturating_add(t);
            c.set(at);
            add_here(slot, t);
        } else {
            add(slot, t);
        }
    });
}

/// `Host::submit`: a settle of flights (or a wait for the relay) inside the
/// preparation took `took`; `prep_ms` leaves it out, and so does the stage.
#[inline]
pub(crate) fn settled(took: Duration) {
    if on() {
        carve(SETTLE, took);
    }
}

/// `crate::heapfeed::cut` (the probe on): the waits for writes in place
/// took `took` (`direct::wait_written`, timed around the calls): carved out
/// of the stage, and counted in `heapfeed_ms`.
pub(crate) fn direct_waited(took: Duration) {
    carve(CUT, took);
    crate::host::note_hitch_us(crate::host::HITCH_HEAPFEED, took.as_micros() as u64);
}

/// A refresh of host copies (or its asking ahead) took `took` of wall time
/// on this thread (`Batch::update`, `Batch::flush` in `crate::host`).
#[inline]
pub(crate) fn refreshed(took: Duration) {
    if !on() {
        return;
    }
    let at = stage_now();
    if !preparing(at) {
        return;
    }
    let t = ns(took);
    add_here(REFRESH, t);
    counted(t);
    if at == STEPS {
        add_here(REFRESH_STEPS, t);
    }
}

/// Where a step of the lists begins (`Host::run_deferred`): what this
/// thread has counted elsewhere so far; 0 with the probe off.
#[inline]
pub(crate) fn step_mark() -> u64 {
    if on() { COUNTED.with(Cell::get) } else { 0 }
}

/// One of our CPU steps (a copy, a fill, a run) took `took`, from the
/// [`step_mark`] `mark`: less the refreshes and calls counted meanwhile.
#[inline]
pub(crate) fn cpu_step(took: Duration, mark: u64) {
    if on() && stage_now() == STEPS {
        let meanwhile = COUNTED.with(Cell::get).wrapping_sub(mark);
        add_here(CPU_STEPS, ns(took).saturating_sub(meanwhile));
    }
}

/// [`cpu_step`] from `started` (read here, with the probe on).
#[inline]
pub(crate) fn cpu_step_since(started: Option<Instant>, mark: u64) {
    if on()
        && let Some(started) = started
    {
        cpu_step(started.elapsed(), mark);
    }
}

/// Now, with the probe on (for [`declared`]).
#[inline]
pub(crate) fn clock() -> Option<Instant> {
    if on() { Some(Instant::now()) } else { None }
}

/// A declaration of ranges shaders write (or close to refreshes), from
/// [`clock`]'s `since`.
#[inline]
pub(crate) fn declared(since: Option<Instant>) {
    if let Some(since) = since {
        let t = ns(since.elapsed());
        if stage_now() == NONE { add(DECLARED, t) } else { add_here(DECLARED, t) }
    }
}

/// What a kernel call is, for the sums.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Call {
    /// `GetWriteWatch`.
    Watch,
    /// `VirtualProtect`, `VirtualQuery` (the guarded blocks).
    Guard,
    /// Any other call into the system (reads, writes, changes of mapping).
    Other,
}

/// What the thread is doing, by `crate::vmcalls`'s phase.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Doing {
    /// A refresh of host copies (`RefreshOne`, `RefreshSmall`, `RefreshWide`).
    Refresh,
    /// A declaration (`Declare`).
    Declare,
    Other,
}

/// `crate::vmcalls::timed` (the probe on): a kernel call of `took_ns`.
pub(crate) fn kernel(call: Call, doing: Doing, took_ns: u64) {
    let at = stage_now();
    if at == NONE {
        out(K_OUT_N, 1);
        out(K_OUT, took_ns);
        return;
    }
    if !preparing(at) {
        add_here(K_SUB_N, 1);
        add_here(K_SUB, took_ns);
        return;
    }
    add_here(K_PREP_N, 1);
    add_here(K_PREP, took_ns);
    match call {
        Call::Watch => {
            add_here(W_N, 1);
            add_here(W, took_ns);
        }
        Call::Guard => {
            add_here(G_N, 1);
            add_here(G, took_ns);
        }
        Call::Other => return,
    }
    if doing != Doing::Refresh {
        // (A refresh's calls are in its wall time, counted already.)
        counted(took_ns);
    }
    let slot = match doing {
        Doing::Refresh => WG_REFRESH,
        Doing::Declare => WG_DECLARE,
        Doing::Other => match at {
            ASK => {
                if call == Call::Guard {
                    add_here(G_ASK, took_ns);
                }
                WG_ASK
            }
            STEPS => WG_STEPS,
            SNAPSHOTS => WG_SNAP,
            CARD => WG_CARD,
            _ => return,
        },
    };
    add_here(slot, took_ns);
}

/// A frame's (or 5 s') sums.
struct Sums([u64; SLOTS]);

impl Sums {
    fn get(&self, slot: usize) -> u64 {
        self.0[slot]
    }

    fn stage(&self, s: u8) -> u64 {
        self.0[s as usize]
    }

    /// The preparation's stages, summed, with the waits for writes in place
    /// (ns): what `prep_ms` counts.
    fn prep(&self) -> u64 {
        (stage::SENDS..=stage::CARD).map(|s| self.stage(s)).sum::<u64>() + self.get(CUT)
    }

    /// Before the preparation (lock to begin), after it (touch to sync).
    fn before(&self) -> u64 {
        (stage::LOCK..=stage::BEGIN).map(|s| self.stage(s)).sum()
    }

    fn after(&self) -> u64 {
        (stage::TOUCH..=stage::SYNC).map(|s| self.stage(s)).sum()
    }

    /// The coherence parts (ns): write watch, guards, mirrors, gathering,
    /// declarations, writes in place.
    fn coherence(&self) -> [u64; 6] {
        let g = |slot| self.get(slot);
        let watch_in_ask = g(WG_ASK).saturating_sub(g(G_ASK));
        let watch = self.stage(ASK).saturating_sub(g(G_ASK)) + g(W).saturating_sub(watch_in_ask);
        let guard = g(G);
        let mirror = g(REFRESH).saturating_sub(g(WG_REFRESH)) + self.stage(CARD).saturating_sub(g(WG_CARD));
        let gather = self
            .stage(STEPS)
            .saturating_sub(g(REFRESH_STEPS))
            .saturating_sub(g(CPU_STEPS))
            .saturating_sub(g(DECLARED))
            .saturating_sub(g(WG_STEPS));
        let declare = g(DECLARED).saturating_sub(g(WG_DECLARE)) + self.stage(SNAPSHOTS).saturating_sub(g(WG_SNAP));
        [watch, guard, mirror, gather, declare, g(CUT)]
    }
}

/// Nanoseconds shown as milliseconds, two decimals.
pub(crate) struct Ms(pub(crate) u64);

impl std::fmt::Display for Ms {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{:.2}", self.0 as f64 / 1e6)
    }
}

/// The fields this frame adds to the hitch line.
pub(crate) struct Frame {
    /// Kernel calls of the submitting threads in submissions (all stages).
    pub(crate) vm_calls: u64,
    pub(crate) vm: Ms,
    /// Of them, in the preparation.
    pub(crate) vm_prep: Ms,
    /// Kernel calls outside submissions (every thread).
    pub(crate) vm_out_calls: u64,
    pub(crate) vm_out: Ms,
    pub(crate) coherence: Ms,
    pub(crate) watch: Ms,
    pub(crate) guard: Ms,
    pub(crate) mirror: Ms,
    pub(crate) gather: Ms,
    pub(crate) declare: Ms,
    pub(crate) direct: Ms,
    pub(crate) watch_calls: u64,
    pub(crate) guard_calls: u64,
    pub(crate) refresh: Ms,
    pub(crate) cpu_steps: Ms,
    pub(crate) declared: Ms,
    pub(crate) settle: Ms,
    pub(crate) prep: Ms,
    pub(crate) before: Ms,
    /// Of `before`, its last stage: the images the submission needs, made
    /// ready just ahead of the preparation.
    pub(crate) begin: Ms,
    pub(crate) after: Ms,
    pub(crate) submissions: u64,
    /// The stages of the preparation, sends to card ([`stage::NAMES`]).
    pub(crate) stages: [Ms; 9],
}

/// At each present (`Meter::frame`): this frame's sums, taken; `None` with
/// the probe off.
pub(crate) fn frame() -> Option<Frame> {
    if !on() {
        return None;
    }
    let v: [u64; SLOTS] = std::array::from_fn(|i| NOW[i].swap(0, Relaxed));
    for (t, &x) in TOTAL.iter().zip(&v) {
        if x != 0 {
            t.fetch_add(x, Relaxed);
        }
    }
    TOTAL_FRAMES.fetch_add(1, Relaxed);
    let s = Sums(v);
    let parts = s.coherence();
    let [watch, guard, mirror, gather, declare, direct] = parts;
    Some(Frame {
        vm_calls: s.get(K_PREP_N) + s.get(K_SUB_N),
        vm: Ms(s.get(K_PREP) + s.get(K_SUB)),
        vm_prep: Ms(s.get(K_PREP)),
        vm_out_calls: s.get(K_OUT_N),
        vm_out: Ms(s.get(K_OUT)),
        coherence: Ms(parts.iter().sum()),
        watch: Ms(watch),
        guard: Ms(guard),
        mirror: Ms(mirror),
        gather: Ms(gather),
        declare: Ms(declare),
        direct: Ms(direct),
        watch_calls: s.get(W_N),
        guard_calls: s.get(G_N),
        refresh: Ms(s.get(REFRESH)),
        cpu_steps: Ms(s.get(CPU_STEPS)),
        declared: Ms(s.get(DECLARED)),
        settle: Ms(s.get(SETTLE)),
        prep: Ms(s.prep()),
        before: Ms(s.before()),
        begin: Ms(s.stage(stage::BEGIN)),
        after: Ms(s.after()),
        submissions: s.get(SUBMISSIONS),
        stages: std::array::from_fn(|i| Ms(v[stage::SENDS as usize + i])),
    })
}

/// Every 5 s (the frame line's report): the probe's lines, at INFO.
pub(crate) fn report() {
    if !on() {
        return;
    }
    let n = TOTAL_FRAMES.swap(0, Relaxed);
    let v: [u64; SLOTS] = std::array::from_fn(|i| TOTAL[i].swap(0, Relaxed));
    if n == 0 {
        return;
    }
    let s = Sums(v);
    let frames = n as f64;
    let ms = |x: u64| x as f64 / 1e6 / frames;
    let per = |x: u64| x as f64 / frames;
    let stages = (0..stage::COUNT)
        .map(|i| format!("{} {:.2}", stage::NAMES[i], ms(v[i])))
        .collect::<Vec<_>>()
        .join(", ");
    tracing::info!(
        "coherence probe (HNH K0) per frame over {n} frames: {:.1} submissions; preparation {:.2} ms (stages sends to \
         card, and the waits for writes in place), before it {:.2} ms, after it {:.2} ms; settles left out {:.2} ms",
        per(s.get(SUBMISSIONS)),
        ms(s.prep()),
        ms(s.before()),
        ms(s.after()),
        ms(s.get(SETTLE)),
    );
    tracing::info!("  stages of the submissions per frame, ms: {stages}; writes in place waited {:.2}", ms(s.get(CUT)));
    let parts = s.coherence();
    let [watch, guard, mirror, gather, declare, direct] = parts;
    tracing::info!(
        "  coherence per frame {:.2} ms: write watch {:.2}, guarded blocks {:.2}, mirrors {:.2}, gathering of steps \
         {:.2}, declarations {:.2}, writes in place {:.2}; refreshes of host copies {:.2} ms ({:.2} in the steps), our \
         CPU steps {:.2} ms, declarations timed {:.2} ms",
        ms(parts.iter().sum()),
        ms(watch),
        ms(guard),
        ms(mirror),
        ms(gather),
        ms(declare),
        ms(direct),
        ms(s.get(REFRESH)),
        ms(s.get(REFRESH_STEPS)),
        ms(s.get(CPU_STEPS)),
        ms(s.get(DECLARED)),
    );
    tracing::info!(
        "  kernel calls per frame: preparing {:.0} ({:.2} ms; write watch {:.0} calls {:.2} ms, guards {:.0} calls \
         {:.2} ms), elsewhere in submissions {:.0} ({:.2} ms), outside submissions {:.0} ({:.2} ms, all threads)",
        per(s.get(K_PREP_N)),
        ms(s.get(K_PREP)),
        per(s.get(W_N)),
        ms(s.get(W)),
        per(s.get(G_N)),
        ms(s.get(G)),
        per(s.get(K_SUB_N)),
        ms(s.get(K_SUB)),
        per(s.get(K_OUT_N)),
        ms(s.get(K_OUT)),
    );
    // The diagnostics build's report (`crate::copystat`) takes the counts by
    // phase itself.
    #[cfg(not(feature = "diagnostics"))]
    crate::vmcalls::report_info(frames);
}

/// The lines of the copy queue and of copies in the card's memory: at INFO
/// with the probe on, at DEBUG (what a release build drops) as before
/// otherwise.
macro_rules! debug_or_info {
    ($($arg:tt)*) => {
        if crate::hnh_sonde::on() {
            tracing::info!($($arg)*)
        } else {
            tracing::debug!($($arg)*)
        }
    };
}
pub(crate) use debug_or_info;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hnh_sonde_switch_words() {
        assert_eq!(parse(None), Some(false));
        for w in ["", "0", "off", "OFF", "false", "no", " no "] {
            assert_eq!(parse(Some(w)), Some(false), "{w}");
        }
        for w in ["1", "on", "On", "true", "yes", " 1 "] {
            assert_eq!(parse(Some(w)), Some(true), "{w}");
        }
        assert_eq!(parse(Some("2")), None);
    }

    #[test]
    fn hnh_sonde_coherence_parts_add_up() {
        // One frame, by hand (ns). The preparation's stages: asking 1 ms,
        // steps 4 ms, flush 0.6 ms, snapshots 0.3 ms, card 0.2 ms, and
        // 0.4 ms of waits for writes in place.
        let mut v = [0u64; SLOTS];
        v[ASK as usize] = 1_000_000;
        v[STEPS as usize] = 4_000_000;
        v[stage::FLUSH as usize] = 600_000;
        v[SNAPSHOTS as usize] = 300_000;
        v[CARD as usize] = 200_000;
        v[CUT] = 400_000;
        // Refreshes: 2 ms, 1.5 of them in the steps, 0.5 in the flush.
        v[REFRESH] = 2_000_000;
        v[REFRESH_STEPS] = 1_500_000;
        // Our CPU steps 0.5 ms (their refreshes left out), declarations 0.25 ms.
        v[CPU_STEPS] = 500_000;
        v[DECLARED] = 250_000;
        // Write-watch calls: 0.6 in the asking, 0.3 in refreshes.
        // Guards: 0.1 in the asking, 0.05 in refreshes, 0.02 in the steps,
        // 0.03 in declarations.
        v[W] = 600_000 + 300_000;
        v[G] = 100_000 + 50_000 + 20_000 + 30_000;
        v[WG_ASK] = 700_000;
        v[G_ASK] = 100_000;
        v[WG_REFRESH] = 350_000;
        v[WG_STEPS] = 20_000;
        v[WG_DECLARE] = 30_000;
        let s = Sums(v);
        let [watch, guard, mirror, gather, declare, direct] = s.coherence();
        // The asking less its guards (0.9), plus the write-watch calls outside it (0.3).
        assert_eq!(watch, 900_000 + 300_000);
        assert_eq!(guard, 200_000);
        // Refreshes less their calls (1.65), plus the card stage (0.2).
        assert_eq!(mirror, 1_650_000 + 200_000);
        // Steps less refreshes, CPU steps, declarations and calls: 4 - 1.5 - 0.5 - 0.25 - 0.02.
        assert_eq!(gather, 1_730_000);
        // Declarations less their calls (0.22), plus the snapshots (0.3).
        assert_eq!(declare, 220_000 + 300_000);
        assert_eq!(direct, 400_000);
        // Every nanosecond once: coherence and our CPU steps make the
        // preparation, but for the flush stage's own work outside its
        // refreshes (0.6 - 0.5).
        let coherence = watch + guard + mirror + gather + declare + direct;
        assert_eq!(coherence + 500_000 + 100_000, s.prep());
    }

    /// The tests that read or change the frame's sums, one at a time.
    static FRAME_SUMS: std::sync::Mutex<()> = std::sync::Mutex::new(());

    fn frame_sums() -> std::sync::MutexGuard<'static, ()> {
        FRAME_SUMS.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    #[test]
    #[cfg(not(feature = "diagnostics"))]
    fn hnh_sonde_calls_outside_submissions_wait_on_their_thread() {
        let _one = frame_sums();
        std::thread::spawn(|| {
            let sums = || [NOW[K_OUT_N].load(Relaxed), NOW[K_OUT].load(Relaxed)];
            let before = sums();
            // A thread in no submission (no stage).
            kernel(Call::Watch, Doing::Other, 1_234);
            kernel(Call::Other, Doing::Refresh, 766);
            assert_eq!(sums(), before);
            flush_out();
            assert_eq!(sums(), [before[0] + 2, before[1] + 2_000]);
            flush_out();
            assert_eq!(sums(), [before[0] + 2, before[1] + 2_000]);
            // (The frame's sums as they were, for the other tests.)
            NOW[K_OUT_N].fetch_sub(2, Relaxed);
            NOW[K_OUT].fetch_sub(2_000, Relaxed);
        })
        .join()
        .unwrap();
    }

    #[test]
    fn hnh_sonde_off_counts_nothing() {
        let _one = frame_sums();
        // With the probe off (`STATE` 1) nothing is added and no frame is given.
        STATE.store(1, Relaxed);
        settled(Duration::from_millis(1));
        refreshed(Duration::from_millis(1));
        cpu_step(Duration::from_millis(1), step_mark());
        declared(clock());
        assert!(frame().is_none());
        assert_eq!(submission_begins(), OFF);
        assert!(NOW.iter().all(|c| c.load(Relaxed) == 0));
    }
}
