//! `LARP_HEAP_DIRECT` (automatic; LarpCity #5707, after Nipeno's
//! `RicerBoy/DropItLikeItsHot#289` design): the fed heap's card buffer in
//! card memory the CPU maps (GPU_UPLOAD, `Shadow::fed_copy`), and an
//! announcement written into it in place where that is as safe as the
//! queued copy it replaces.
//!
//! The queued copy (`Feed::queue`) puts the bytes up on the copy queue just
//! ahead of the next submission, and every submission waits for the copy
//! queue (`Host::behind_copies`): much of the graphics queue's idle a frame
//! is that wait. Written in place, the bytes need no copy and no wait.
//!
//! The cut. A queued copy goes with the first host submission that takes
//! the feed's copies after it was queued (`heapfeed::send`, inside
//! `Host::submit`, under the submission lock). Since submit-ahead the
//! title's `ExecuteCommandLists` usually returns before that: its calls wait
//! in submit-ahead's line or on a queue held at a wait for a memory value,
//! and `Host::submit` runs later on the submit thread. So the moment that
//! decides which submission sees a queued copy is the host submission's cut,
//! not the title's call. Writes in place are numbered by the same moment:
//! [`cut_locked`] is called in every `Host::submit` right after its last
//! take of the feed's copies, under the feed's lock, and it waits for the
//! bytes of every write in place decided before it. A write in place decided
//! before submission `n`'s cut is seen by `n` whole, exactly as a copy queued
//! then would be.
//!
//! Per [`SPAN`]-byte stripe of the heap, two marks, each a host submission
//! number:
//! - `COPY`: the submission whose cut took the newest queued copy into the
//!   stripe, or [`PENDING`] while that copy waits for a cut. Its copy has run
//!   once that submission has finished (`crate::host::finished`). Until then
//!   a write in place could be overwritten by that older copy, so the stripe
//!   is queued.
//! - `DIRECT`: the first submission that can see the stripe's newest write
//!   in place: the one after the newest cut when the write was decided. While
//!   that submission is cut and not finished, a write in place could change
//!   bytes it reads, so the stripe is queued instead, as today: its copy goes
//!   with the next cut.
//!
//! Title submissions waiting in submit-ahead's line (or held at a memory
//! wait) are not counted as in flight, on purpose: none of them is cut yet,
//! so a write in place before their cut reaches each of them whole, and the
//! queued copy that would replace it would be taken by the very same cut and
//! reach the same submission.
//!
//! Needs GPU upload heaps: Windows 11 24H2 or later with a large BAR (on
//! older releases the runtime has none, and the heap is fed through the copy
//! queue whatever the switch says).
//!
//! Local adaptation: announcements travel the single-lock feed path while in
//! use (never the shard path), so every queue, mark and cut meets under the
//! feed's lock exactly as above. The write-combining drain after bytes land
//! uses an `SFENCE` on x86-64 (cheaper than a full `SeqCst` fence); other
//! architectures keep the `SeqCst` fence.
//!
//! HNH build (14 Dec 2026, memory team, K1; modified from VODKA 0.7.1 by
//! skuza, GPL-3.0-or-later like the rest of this file):
//! `LARP_HNH_ATTENTE_DIRECTE=1` (off by default: without it the cut waits as
//! VODKA does) parks the cut's wait for the writes in place on their count,
//! and the last writer wakes it ([`wait_parked`]), where it slept by 1 ms
//! steps; the wait's cost is counted either way ([`waits`]), and with
//! `LARP_HNH_ATTENTE_DIRECTE_JOURNAL=1` (off by default) written to the log
//! every 10 s ([`report_text`]).

use std::sync::OnceLock;
use std::sync::atomic::{AtomicU64, Ordering::Acquire, Ordering::Relaxed, Ordering::Release};
use std::sync::atomic::{AtomicUsize, Ordering::SeqCst};

/// HNH, essai `annonces`: the announcements written in place without the feed's lock.
pub(super) mod hnh_bandes;

/// Bytes of a stripe: the heap's title range is cut into stripes of this
/// size from address 0.
const SPAN: usize = 64 << 10;

/// Opt-in CPU-mapped card memory (`LARP_HEAP_DIRECT=1|on|true|auto`;
/// adapted from VGLALALA/vodka-rdna#79, @ddxsuperman). Defaults off because
/// the parallel `written_sharded` path measured higher mean/1%-low FPS and
/// lower P95/P99 latency on 6C/12T CPU-bound city runs. Read once.
pub(crate) fn wanted() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| requested(std::env::var("LARP_HEAP_DIRECT").ok().as_deref()))
}

fn requested(value: Option<&str>) -> bool {
    value.is_some_and(|v| {
        let v = v.trim();
        v == "1"
            || v.eq_ignore_ascii_case("auto")
            || v.eq_ignore_ascii_case("on")
            || v.eq_ignore_ascii_case("true")
    })
}

/// Whether the fed heap may be made in CPU-mapped card memory: requires
/// D3D12 GPU upload heap support (`D3D12_FEATURE_D3D12_OPTIONS16::GPUUploadHeapSupported`).
pub(crate) fn mapped_heap_allowed(upload_heaps: bool) -> bool {
    upload_heaps
}

/// A stripe's `COPY` mark while its newest queued copy waits for a cut.
const PENDING: u64 = u64::MAX;

/// Whether a write in place is safe for a stripe whose marks are `copy` and
/// `direct`, with submissions up to `cut` cut and up to `finished` done.
pub(crate) fn may_write(copy: u64, direct: u64, finished: u64, cut: u64) -> bool {
    let copy_landed = copy <= finished;
    let seen_in_flight = direct > finished && direct <= cut;
    copy_landed && !seen_in_flight
}

/// Why a range may not be written in place ([`Marks::check`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Verdict {
    InPlace,
    /// A queued copy into a stripe has not run (or not been cut).
    CopyPending,
    /// A submission in flight is the first to see a stripe's newest write in place.
    InFlight,
}

/// The two marks of every stripe of the heap.
struct Marks {
    copy: Box<[AtomicU64]>,
    direct: Box<[AtomicU64]>,
}

fn stripes_of(from: usize, to: usize) -> std::ops::RangeInclusive<usize> {
    from / SPAN..=(to - 1) / SPAN
}

impl Marks {
    /// For a heap of `heap_len` bytes whose first fill is queued: every
    /// stripe waits for its cut.
    fn new(heap_len: usize) -> Marks {
        let stripes = heap_len.div_ceil(SPAN);
        Marks {
            copy: (0..stripes).map(|_| AtomicU64::new(PENDING)).collect(),
            direct: (0..stripes).map(|_| AtomicU64::new(0)).collect(),
        }
    }

    /// Heap offsets `[from, to)` (`from < to`) against submissions cut up to
    /// `cut` and finished up to `finished`.
    fn check(&self, from: usize, to: usize, finished: u64, cut: u64) -> Verdict {
        let mut verdict = Verdict::InPlace;
        for s in stripes_of(from, to) {
            let (Some(c), Some(d)) = (self.copy.get(s), self.direct.get(s)) else { return Verdict::CopyPending };
            let (c, d) = (c.load(Relaxed), d.load(Relaxed));
            if !may_write(c, d, finished, cut) {
                if c > finished {
                    return Verdict::CopyPending;
                }
                verdict = Verdict::InFlight;
            }
        }
        verdict
    }

    /// `[from, to)` written in place with submissions up to `cut` cut: the
    /// next one is the first to see it.
    fn wrote(&self, from: usize, to: usize, cut: u64) {
        let fast = c29_marks::enabled();
        for s in stripes_of(from, to) {
            if let Some(d) = self.direct.get(s) {
                if fast {
                    c29_marks::advance(d, cut + 1);
                } else {
                    d.fetch_max(cut + 1, Relaxed);
                }
            }
        }
    }

    /// `[from, to)` queued for a copy: pending until a cut takes it.
    fn queued(&self, from: usize, to: usize) {
        for s in stripes_of(from, to) {
            if let Some(c) = self.copy.get(s) {
                c.store(PENDING, Relaxed);
            }
        }
    }

    /// Submission `number`'s cut took the queued copies into `[at, at + len)`
    /// of `ranges`: every copy queued so far (a take empties the feed's list, all
    /// under its lock), so each stripe's newest copy is among them.
    fn sent(&self, ranges: impl Iterator<Item = (u64, u64)>, number: u64) {
        for (at, len) in ranges.filter(|&(_, len)| len > 0) {
            for s in stripes_of(at as usize, (at + len) as usize) {
                if let Some(c) = self.copy.get(s) {
                    c.store(number, Relaxed);
                }
            }
        }
    }
}

static MARKS: OnceLock<Marks> = OnceLock::new();

/// The newest host submission past its cut ([`cut_locked`]). Set under the
/// feed's lock.
static CUT: AtomicU64 = AtomicU64::new(0);

/// The newest host submission whose lists were handed to the card
/// ([`executed`], fired from `Host::submit` right after `send_groups` /
/// `send_lists`, on every path past the cut via a guard). P0 (#5707): a
/// write in place decided while `CUT > EXECUTED` would be stamped
/// `CUT + 1` ("first seen by N+1") yet land in card memory ahead of
/// submission N's GPU reads, tearing across them; while the window is open
/// every write falls back to its queued copy instead.
static EXECUTED: AtomicU64 = AtomicU64::new(0);

/// Raised at each cut, under the feed's lock; writes in place decided under
/// it are counted in [`WRITING`] by its parity until their bytes are written.
static EPOCH: AtomicU64 = AtomicU64::new(0);
static WRITING: [AtomicU64; 2] = [const { AtomicU64::new(0) }; 2];

/// Writes in place and bytes; announcements queued instead because of a
/// mark (copy pending, submission in flight) and bytes; since the last line.
pub(super) static COUNTS: [AtomicU64; 6] = [const { AtomicU64::new(0) }; 6];

/// Whether writes in place are in use (the heap is in card memory the CPU
/// maps and was filled): one load.
pub(super) fn in_use() -> bool {
    MARKS.get().is_some()
}

/// The heap's `heap_len` bytes went up whole by a queued copy (the first
/// fill): every stripe waits for its cut.
pub(super) fn start(heap_len: usize) {
    let _ = c29_marks::enabled();
    let _ = MARKS.set(Marks::new(heap_len));
}

/// Whether a cut submission has not been handed to the card yet (P0,
/// #5707): writes in place must fall back to their queued copies meanwhile.
pub(super) fn post_cut() -> bool {
    CUT.load(Acquire) != EXECUTED.load(Acquire)
}

/// Heap offsets `[from, to)` (`from < to`): whether they may be written in
/// place now. Under the feed's lock. Counted.
pub(super) fn may(from: usize, to: usize) -> bool {
    let Some(m) = MARKS.get() else { return false };
    // P0: decided after a cut but before its execute, a write stamped
    // `CUT + 1` would land ahead of that submission's GPU reads.
    if post_cut() {
        COUNTS[4].fetch_add(1, Relaxed);
        COUNTS[5].fetch_add((to - from) as u64, Relaxed);
        return false;
    }
    let verdict = m.check(from, to, crate::host::finished(), CUT.load(Relaxed));
    count_verdict(verdict, (to - from) as u64)
}

#[inline]
fn count_verdict(verdict: Verdict, bytes: u64) -> bool {
    match verdict {
        Verdict::InPlace => {}
        Verdict::CopyPending => {
            COUNTS[2].fetch_add(1, Relaxed);
            COUNTS[3].fetch_add(bytes, Relaxed);
        }
        Verdict::InFlight => {
            COUNTS[4].fetch_add(1, Relaxed);
            COUNTS[5].fetch_add(bytes, Relaxed);
        }
    }
    verdict == Verdict::InPlace
}

/// Heap offsets `[from, to)` are to be written in place: marked, under the
/// feed's lock.
pub(super) fn wrote(from: usize, to: usize) {
    COUNTS[0].fetch_add(1, Relaxed);
    COUNTS[1].fetch_add((to - from) as u64, Relaxed);
    if let Some(m) = MARKS.get() {
        m.wrote(from, to, CUT.load(Relaxed));
    }
}

/// Heap offsets `[from, to)` were queued for a copy. Under the feed's lock.
pub(super) fn queued(from: usize, to: usize) {
    if let Some(m) = MARKS.get() {
        m.queued(from, to);
    }
}

/// Submission `number`'s take of the queued copies (heap-relative offsets).
/// Under the feed's lock.
pub(super) fn sent(ranges: impl Iterator<Item = (u64, u64)>, number: u64) {
    if let Some(m) = MARKS.get() {
        m.sent(ranges, number);
    }
}

/// `n` writes in place decided under the feed's lock (held): counted until
/// their bytes are written ([`written`]); the epoch to give it.
pub(super) fn writing(n: usize) -> u64 {
    let epoch = EPOCH.load(Relaxed);
    WRITING[(epoch & 1) as usize].fetch_add(n as u64, Release);
    epoch
}

/// The `n` writes of `epoch` ([`writing`]) have their bytes in the card
/// buffer. The fence drains the processor's write-combining buffers first:
/// an `SFENCE` on x86-64 (cheaper than a full `SeqCst` fence, and enough:
/// only the CPU's WC stores must land before the GPU is told), a `SeqCst`
/// fence elsewhere. With `LARP_HNH_ATTENTE_DIRECTE`, the last of the writes
/// counted wakes a cut parked on the count ([`land`]).
pub(super) fn written(epoch: u64, n: usize) {
    #[cfg(target_arch = "x86_64")]
    // SAFETY: `SFENCE` only orders the CPU's own stores; no memory is
    // touched.
    unsafe {
        std::arch::x86_64::_mm_sfence()
    };
    #[cfg(not(target_arch = "x86_64"))]
    std::sync::atomic::fence(std::sync::atomic::Ordering::SeqCst);
    let slot = (epoch & 1) as usize;
    // One wake only: `LARP_HNH_FEED_REVEIL`'s when it is set, else K1's.
    if matches!(wait_mode(), WaitMode::Notify | WaitMode::Hybrid) {
        finish_write(&WRITING[slot], n as u64, &REVEIL_PARKED[slot]);
    } else {
        land(&WRITING[slot], n as u64, woken(), &PARKED, crate::fence::wake_address);
    }
}

/// Tests: the writes in place counted with `epoch`'s that have not landed.
#[cfg(test)]
pub(super) fn in_flight(epoch: u64) -> u64 {
    WRITING[(epoch & 1) as usize].load(Acquire)
}

/// Submission `number` is past its last take of the feed's copies, under the
/// feed's lock (held when the heap is written in place; with buffer objects'
/// writes in place alone, not needed: theirs are decided under their own
/// lock and written inside the close's call, or by the threads it hands them
/// to, `crate::shadow::recopie`): from here on a write in place
/// is first seen by the next one. The epoch whose writes the cut waits for
/// ([`wait_written`]).
pub(super) fn cut_locked(number: u64) -> u64 {
    CUT.fetch_max(number, Relaxed);
    EPOCH.fetch_add(1, Relaxed)
}

/// The newest host submission past its cut ([`cut_locked`]).
pub(super) fn cut_now() -> u64 {
    CUT.load(Relaxed)
}

/// Submission `number`'s lists were handed to the card: from here on a write
/// decided in place is first seen by a later submission, so the post-cut
/// window closes. Fired on every path past the cut (a guard in
/// `Host::submit`); `fetch_max` so a stale fire can never move it back.
pub(super) fn executed(number: u64) {
    // (HNH, essai `annonces`: decided with no lock, a write sees the marks and the path set before.)
    EXECUTED.fetch_max(number, Release);
}

/// The cut's second epoch bump, for object-direct closes: call while holding
/// `OWNED_SENDS` (`crate::shadow`), after [`cut_locked`]. Closes enter their
/// write epoch under that same lock, so one is either counted in an epoch
/// the cut waits for or enters the next one (decided after the cut, hence
/// covered by the [`post_cut`] gate). Returns the waited epoch.
pub(super) fn bump_epoch_locked() -> u64 {
    EPOCH.fetch_add(1, Relaxed)
}

// HNH GPT, P1 (GPL-3.0-or-later). Same cut, SFENCE and zero predicate as
// the original code. Only the wait itself changes. The "mesure" variant
// times the original implementation with the same counters as the trial.
// Set, it goes before `LARP_HNH_ATTENTE_DIRECTE` (K1, below): never both.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum WaitMode { Original, Measure, Notify, Hybrid }

fn wait_mode() -> WaitMode {
    static MODE: OnceLock<WaitMode> = OnceLock::new();
    *MODE.get_or_init(|| match std::env::var("LARP_HNH_FEED_REVEIL").as_deref() {
        Ok("1") => WaitMode::Notify,
        Ok("hybride") => WaitMode::Hybrid,
        Ok("mesure") => WaitMode::Measure,
        _ => WaitMode::Original,
    })
}

/// Whether the last writer wakes the cut, by either switch.
fn woken() -> bool {
    match wait_mode() {
        WaitMode::Notify | WaitMode::Hybrid => true,
        WaitMode::Measure => false,
        WaitMode::Original => attente_directe(),
    }
}

// Separate registrations for each parity. Together the SeqCst operations
// ensure that the writer sees the registration or the waiter sees zero.
static REVEIL_PARKED: [AtomicU64; 2] = [const { AtomicU64::new(0) }; 2];
static BLOCKED: [AtomicU64; 5] = [const { AtomicU64::new(0) }; 5];

#[inline]
fn finish_write(writing: &AtomicU64, n: u64, parked: &AtomicU64) {
    if writing.fetch_sub(n, SeqCst) == n && parked.load(SeqCst) != 0 {
        crate::fence::wake_address(writing.as_ptr().cast());
    }
}

// A change before registration, an early wake, or a timeout cannot release
// a submission until the whole batch is visible. No busy loop or yield.
fn wait_until_written(writing: &AtomicU64, parked: &AtomicU64) -> u64 {
    parked.fetch_add(1, SeqCst);
    let mut timeouts = 0;
    loop {
        let n = writing.load(SeqCst);
        if n == 0 {
            break;
        }
        // SAFETY: both addresses refer to live, aligned u64s of the same
        // size. The existing fence wrapper sleeps on unsupported systems.
        let changed = unsafe {
            crate::fence::wait_on_address(
                writing.as_ptr().cast(),
                std::ptr::from_ref(&n).cast(),
                std::mem::size_of::<u64>(),
                1,
            )
        };
        timeouts += u64::from(!changed);
    }
    parked.fetch_sub(1, SeqCst);
    timeouts
}

// Do not park for short stores. Falling through registers under the
// existing wake protocol which checks zero again after registration.
fn wait_hybrid1910(writing: &AtomicU64, parked: &AtomicU64) -> u64 {
    for _ in 0..128 {
        if writing.load(Acquire) == 0 { return 0; }
        std::hint::spin_loop();
    }
    wait_until_written(writing, parked)
}

#[cfg(test)]
mod gpt1910_tests {
    use super::*;
    #[test]
    fn both_counters_and_partial_completion_are_ordered() {
        let w = AtomicU64::new(0);
        let parked = AtomicU64::new(0);
        let published = AtomicU64::new(0);
        assert_eq!(wait_hybrid1910(&w, &parked), 0);
        for i in 1..=64 {
            w.store(2, Release);
            std::thread::scope(|s| {
                let reader = s.spawn(|| {
                    wait_hybrid1910(&w, &parked);
                    published.load(Relaxed)
                });
                finish_write(&w, 1, &parked);
                if i % 4 == 0 { std::thread::sleep(std::time::Duration::from_micros(150)); }
                assert!(!reader.is_finished());
                published.store(i, Relaxed);
                finish_write(&w, 1, &parked);
                assert_eq!(reader.join().unwrap(), i);
            });
            assert_eq!(parked.load(Acquire), 0);
        }
    }
}

/// Waits until the writes in place of `epoch` (decided before its cut) have
/// their bytes in the card buffer: a short spin, then yields, then 1 ms sleep
/// backoff to avoid Windows priority-inversion starvation ([`wait_backoff`]);
/// with `LARP_HNH_FEED_REVEIL`, parked on the count ([`wait_until_written`]);
/// else with `LARP_HNH_ATTENTE_DIRECTE`, the same spin and yields, then
/// parked on the count until the last writer wakes it ([`wait_parked`]).
/// Counted in every case ([`waits`]), and logged with
/// `LARP_HNH_ATTENTE_DIRECTE_JOURNAL` ([`journal`]). The feed's lock is not
/// held.
pub(super) fn wait_written(epoch: u64) {
    let slot = (epoch & 1) as usize;
    let writing = &WRITING[slot];
    METER.called();
    if writing.load(Acquire) != 0 {
        let mode = wait_mode();
        let mut timeouts = 0;
        let since = std::time::Instant::now();
        // The writers make the same choice ([`written`]).
        let ended = match mode {
            WaitMode::Notify | WaitMode::Hybrid => {
                let parked = &REVEIL_PARKED[slot];
                timeouts = if mode == WaitMode::Hybrid {
                    wait_hybrid1910(writing, parked)
                } else {
                    wait_until_written(writing, parked)
                };
                Ended::Last { rescued: timeouts > 0 }
            }
            WaitMode::Original if attente_directe() => {
                wait_parked(writing, &PARKED, SPINS, YIELDS, RESCUE_MS, park_on)
            }
            WaitMode::Original | WaitMode::Measure => wait_backoff(writing),
        };
        let took = since.elapsed();
        METER.waited(took, ended);
        if mode != WaitMode::Original {
            let ns = took.as_nanos() as u64;
            BLOCKED[0].fetch_add(1, Relaxed);
            BLOCKED[1].fetch_add(ns, Relaxed);
            BLOCKED[2].fetch_max(ns, Relaxed);
            if ns > OVER_NS {
                BLOCKED[3].fetch_add(1, Relaxed);
            }
            if timeouts > 0 {
                BLOCKED[4].fetch_add(timeouts, Relaxed);
            }
        }
    }
    if journal() {
        METER.report_if_due();
    }
}

// HNH build (14 Dec 2026, memory team, K1; GPL-3.0-or-later like the rest of
// this file, from VODKA 0.7.1 by skuza): `LARP_HNH_ATTENTE_DIRECTE`, the
// cut's wait for writes in place without its 1 ms sleeps. Past VODKA's spin
// and yields, the wait above slept by 1 ms steps: a write that landed 10 us
// into a step still cost the cut the whole step, and the wait was counted
// nowhere. With the switch on it parks on the count instead, and the writer
// that takes the count to zero wakes it: the method of the fed heap's own
// wait in VODKA 0.7.1 (`heapfeed::WriterWaiters`, `writers_done`), on the
// same primitive (`crate::fence::wait_on_address`, `wake_address`).

/// The switch.
const SWITCH: &str = "LARP_HNH_ATTENTE_DIRECTE";

/// VODKA's spin before the yields, and its yields before the last stage.
const SPINS: u32 = 2_000;
const YIELDS: u32 = 256;

/// A park's time limit, in milliseconds: a wake that never came costs one
/// such step, as one of VODKA's sleeps did, and never blocks the cut.
const RESCUE_MS: u32 = 1;

/// A wait longer than this is counted apart ([`Waits::over_0_3_ms`]): K1's
/// bound for the worst 1 % of frames.
const OVER_NS: u64 = 300_000;

/// Cuts parked on a count ([`wait_parked`]): the last writer calls the wake
/// only when one is.
static PARKED: AtomicUsize = AtomicUsize::new(0);

/// Whether the switch's value turns it on; `None` for a value that is
/// neither an on word nor an off word.
fn parse_switch(raw: Option<&str>) -> Option<bool> {
    let Some(raw) = raw else { return Some(false) };
    match raw.trim().to_ascii_lowercase().as_str() {
        "" | "0" | "off" | "false" | "no" => Some(false),
        "1" | "on" | "true" | "yes" => Some(true),
        _ => None,
    }
}

/// A switch of this file, from the environment: [`parse_switch`]'s words;
/// anything else warns and is off.
fn read_switch(name: &str) -> bool {
    let raw = std::env::var(name).ok();
    parse_switch(raw.as_deref()).unwrap_or_else(|| {
        tracing::warn!(
            value = raw.as_deref().unwrap_or(""),
            "{name}: expected 1, on, true, yes, 0, off, false or no; off"
        );
        false
    })
}

/// `LARP_HNH_ATTENTE_DIRECTE=1` (off by default), read once. Unset, empty,
/// `0`, `off`, `false`, `no`: off. `1`, `on`, `true`, `yes`: on. Anything
/// else warns and is off.
fn attente_directe() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| {
        let on = read_switch(SWITCH);
        if on {
            tracing::info!(
                "{SWITCH}=1: the cut's wait for writes in place parks on their count after the \
                 spin and yields, and the last writer wakes it (1 ms limit), not 1 ms sleeps"
            );
        }
        on
    })
}

/// The journal's switch: every [`REPORT_MS`], one INFO line of the cut's
/// waits over that time ([`report_text`]), [`SWITCH`] on or off, so that a
/// run of the build alone gives K1's figure.
const JOURNAL: &str = "LARP_HNH_ATTENTE_DIRECTE_JOURNAL";

/// The journal's period, in milliseconds.
const REPORT_MS: u64 = 10_000;

/// `LARP_HNH_ATTENTE_DIRECTE_JOURNAL=1` (off by default), read once, with
/// [`attente_directe`]'s words.
fn journal() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| read_switch(JOURNAL))
}

/// The journal's line: the waits between two reads of [`Meter`]
/// (`before`, `now`, `secs` apart), the longest of them (`longest_ns`), and
/// which wait ran (`parked`: [`SWITCH`] on). `key=value` words, for the
/// bench's reader. K1's bound: `over_pct` (calls over 0.3 ms) at 1 or less
/// means the worst 1 % of the calls waited 0.3 ms or less.
fn report_text(before: &Waits, now: &Waits, longest_ns: u64, secs: f64, parked: bool) -> String {
    let ms = |ns: u64| ns as f64 / 1e6;
    let calls = now.calls.saturating_sub(before.calls);
    let over = now.over_0_3_ms.saturating_sub(before.over_0_3_ms);
    let over_pct = if calls == 0 { 0.0 } else { over as f64 * 100.0 / calls as f64 };
    let stage = |now: Stage, before: Stage| {
        let ns = now.ns.saturating_sub(before.ns);
        format!("{}:{:.2}ms", now.count.saturating_sub(before.count), ms(ns))
    };
    format!(
        "the cut's waits for writes in place, the last {secs:.1} s: mode={} calls={calls} \
         waits={} wait_ms={:.2} over_0_3_ms={over} over_pct={over_pct:.2} longest_ms={:.3} \
         spin={} yields={} last={} rescued={}",
        if parked { "parked" } else { "vodka" },
        now.waits.saturating_sub(before.waits),
        ms(now.wait_ns.saturating_sub(before.wait_ns)),
        ms(longest_ns),
        stage(now.spin, before.spin),
        stage(now.yields, before.yields),
        stage(now.last, before.last),
        now.rescued.saturating_sub(before.rescued),
    )
}

/// `n` writes counted in `writing` have landed. Off (`on` false): VODKA's
/// decrement, as it was. On: the same decrement, `SeqCst`, and the writer
/// that takes the count to zero wakes the cuts parked on it (`wake`, VODKA's
/// `crate::fence::wake_address` in the build) when `parked` says one is: the
/// other half of [`wait_parked`]'s registration.
fn land(
    writing: &AtomicU64,
    n: u64,
    on: bool,
    parked: &AtomicUsize,
    wake: impl FnOnce(*const std::ffi::c_void),
) {
    if !on {
        writing.fetch_sub(n, Release);
    } else if writing.fetch_sub(n, SeqCst) == n && parked.load(SeqCst) != 0 {
        wake(writing.as_ptr().cast_const().cast());
    }
}

/// VODKA's wait, as it was (the switch off): a short spin, then yields, then
/// 1 ms sleep backoff to avoid Windows priority-inversion starvation. Only
/// says where it ended, for the count.
fn wait_backoff(writing: &AtomicU64) -> Ended {
    for _ in 0..SPINS {
        if writing.load(Acquire) == 0 {
            return Ended::Spin;
        }
        std::hint::spin_loop();
    }
    let mut yields = 0u32;
    let mut slept = false;
    while writing.load(Acquire) != 0 {
        if yields < YIELDS {
            yields += 1;
            std::thread::yield_now();
        } else {
            slept = true;
            std::thread::sleep(std::time::Duration::from_millis(1));
        }
    }
    if slept { Ended::Last { rescued: false } } else { Ended::Yield }
}

/// `LARP_HNH_ATTENTE_DIRECTE`: VODKA's spin and yields (`spins`, `yields`),
/// then parked on the count until the last writer wakes it ([`land`]).
/// Registered in `parked` before the count is read again: either the last
/// writer sees the registration and wakes, or this read sees zero (all four
/// accesses `SeqCst`); a wake between this read and the park finds the count
/// changed, so the park returns at once. Each park lasts `rescue_ms` at most,
/// then the count is read again: a lost wake costs one such step, never the
/// cut. `park` is VODKA's address wait in the build ([`park_on`]); it returns
/// false at its time limit.
fn wait_parked(
    writing: &AtomicU64,
    parked: &AtomicUsize,
    spins: u32,
    yields: u32,
    rescue_ms: u32,
    mut park: impl FnMut(&AtomicU64, u64, u32) -> bool,
) -> Ended {
    for _ in 0..spins {
        if writing.load(Acquire) == 0 {
            return Ended::Spin;
        }
        std::hint::spin_loop();
    }
    for _ in 0..yields {
        if writing.load(Acquire) == 0 {
            return Ended::Yield;
        }
        std::thread::yield_now();
    }
    parked.fetch_add(1, SeqCst);
    let mut timed_out = false;
    loop {
        let count = writing.load(SeqCst);
        if count == 0 {
            break;
        }
        timed_out = !park(writing, count, rescue_ms);
    }
    parked.fetch_sub(1, SeqCst);
    Ended::Last { rescued: timed_out }
}

/// VODKA's address wait (`crate::fence::wait_on_address`) on `writing` while
/// it reads `count`, `ms` at most: true when woken (or when the count had
/// already changed), false at the time limit (and, where address waits are
/// missing, after sleeping `ms`).
fn park_on(writing: &AtomicU64, count: u64, ms: u32) -> bool {
    // SAFETY: `writing` is a live, aligned 8-byte atomic (a static in the
    // build) and `count` an 8-byte local, both alive for the whole call; 8
    // bytes is a width `WaitOnAddress` takes.
    unsafe {
        crate::fence::wait_on_address(
            writing.as_ptr().cast_const().cast(),
            (&raw const count).cast(),
            size_of::<u64>(),
            ms,
        )
    }
}

/// How a wait that found writes still landing at its first look ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Ended {
    /// In the spin.
    Spin,
    /// In the yields.
    Yield,
    /// In the last stage: VODKA's 1 ms sleeps (switch off) or parked on the
    /// count (on); `rescued` when a park's time limit, not a wake, ended it.
    Last { rescued: bool },
}

/// One stage's waits: how many ended there, and their time in nanoseconds.
#[cfg_attr(not(test), allow(dead_code))]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Stage {
    pub(crate) count: u64,
    pub(crate) ns: u64,
}

/// What the cut's waits for writes in place have cost since the start, the
/// switch on or off: totals that only grow, so a reader (the probe, K0)
/// takes the difference between two reads ([`waits`]). Each total is read
/// on its own: a wait ending during a read may show in some and not yet in
/// others.
#[cfg_attr(not(test), allow(dead_code))]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Waits {
    /// Calls of [`wait_written`]: one or two a host submission.
    pub(crate) calls: u64,
    /// Those that found writes still landing at their first look.
    pub(crate) waits: u64,
    /// The time of those, in nanoseconds.
    pub(crate) wait_ns: u64,
    /// The longest of them since the start, in nanoseconds.
    pub(crate) longest_ns: u64,
    /// Those longer than 0.3 ms ([`OVER_NS`]).
    pub(crate) over_0_3_ms: u64,
    /// Ended in the spin.
    pub(crate) spin: Stage,
    /// Ended in the yields.
    pub(crate) yields: Stage,
    /// Ended in the last stage: VODKA's 1 ms sleeps with the switch off,
    /// parked on the count with it on.
    pub(crate) last: Stage,
    /// Parked waits a time limit ended rather than a wake (switch on): the
    /// lost wakes, plus the rare wake that came just after the limit.
    pub(crate) rescued: u64,
}

/// [`Waits`]'s totals.
struct Meter {
    calls: AtomicU64,
    waits: AtomicU64,
    wait_ns: AtomicU64,
    longest_ns: AtomicU64,
    over: AtomicU64,
    /// By stage (spin, yields, last): how many, then nanoseconds.
    stages: [[AtomicU64; 2]; 3],
    rescued: AtomicU64,
    /// The longest wait since the journal's last line ([`Meter::due_report`]).
    period_longest_ns: AtomicU64,
    /// The journal's clock, from its first call.
    start: OnceLock<std::time::Instant>,
    /// When the journal's next line is due, in milliseconds on that clock.
    next_ms: AtomicU64,
    /// The totals at the journal's last line, and when on its clock.
    last: std::sync::Mutex<Option<(Waits, u64)>>,
}

impl Meter {
    const fn new() -> Meter {
        Meter {
            calls: AtomicU64::new(0),
            waits: AtomicU64::new(0),
            wait_ns: AtomicU64::new(0),
            longest_ns: AtomicU64::new(0),
            over: AtomicU64::new(0),
            stages: [const { [const { AtomicU64::new(0) }; 2] }; 3],
            rescued: AtomicU64::new(0),
            period_longest_ns: AtomicU64::new(0),
            start: OnceLock::new(),
            next_ms: AtomicU64::new(REPORT_MS),
            last: std::sync::Mutex::new(None),
        }
    }

    fn called(&self) {
        self.calls.fetch_add(1, Relaxed);
    }

    fn waited(&self, took: std::time::Duration, ended: Ended) {
        let ns = u64::try_from(took.as_nanos()).unwrap_or(u64::MAX);
        self.waits.fetch_add(1, Relaxed);
        self.wait_ns.fetch_add(ns, Relaxed);
        self.longest_ns.fetch_max(ns, Relaxed);
        self.period_longest_ns.fetch_max(ns, Relaxed);
        if ns > OVER_NS {
            self.over.fetch_add(1, Relaxed);
        }
        let (stage, rescued) = match ended {
            Ended::Spin => (0, false),
            Ended::Yield => (1, false),
            Ended::Last { rescued } => (2, rescued),
        };
        self.stages[stage][0].fetch_add(1, Relaxed);
        self.stages[stage][1].fetch_add(ns, Relaxed);
        if rescued {
            self.rescued.fetch_add(1, Relaxed);
        }
    }

    fn read(&self) -> Waits {
        let stage = |i: usize| Stage {
            count: self.stages[i][0].load(Relaxed),
            ns: self.stages[i][1].load(Relaxed),
        };
        Waits {
            calls: self.calls.load(Relaxed),
            waits: self.waits.load(Relaxed),
            wait_ns: self.wait_ns.load(Relaxed),
            longest_ns: self.longest_ns.load(Relaxed),
            over_0_3_ms: self.over.load(Relaxed),
            spin: stage(0),
            yields: stage(1),
            last: stage(2),
            rescued: self.rescued.load(Relaxed),
        }
    }

    /// `LARP_HNH_ATTENTE_DIRECTE_JOURNAL`: the journal's line, when one is
    /// due ([`Meter::due_report`]), to the log.
    fn report_if_due(&self) {
        let start = *self.start.get_or_init(std::time::Instant::now);
        let now_ms = u64::try_from(start.elapsed().as_millis()).unwrap_or(u64::MAX);
        if let Some(line) = self.due_report(now_ms, woken()) {
            tracing::info!("{JOURNAL}: {line}");
        }
    }

    /// The journal's line at `now_ms` on its clock, once [`REPORT_MS`] have
    /// passed since the last one (the first, [`REPORT_MS`] after the
    /// journal's first call): the waits since then ([`report_text`]). `None`
    /// before, or when another thread took this line.
    fn due_report(&self, now_ms: u64, parked: bool) -> Option<String> {
        let next = self.next_ms.load(Relaxed);
        if now_ms < next {
            return None;
        }
        let then = now_ms.saturating_add(REPORT_MS);
        if self.next_ms.compare_exchange(next, then, Relaxed, Relaxed).is_err() {
            return None;
        }
        let now = self.read();
        let longest = self.period_longest_ns.swap(0, Relaxed);
        let mut last = self.last.lock().unwrap_or_else(|e| e.into_inner());
        let (before, at) = (*last).unwrap_or_default();
        *last = Some((now, now_ms));
        let secs = now_ms.saturating_sub(at) as f64 / 1e3;
        Some(report_text(&before, &now, longest, secs, parked))
    }
}

static METER: Meter = Meter::new();

/// The cut's waits for writes in place so far ([`Waits`]), for the probe's
/// lines (`crate::heapfeed::direct_waits`).
#[cfg_attr(not(test), allow(dead_code))]
pub(crate) fn waits() -> Waits {
    METER.read()
}

/// The meter's line (`heapfeed::line`), when in use.
pub(super) fn line(frames: f64) {
    let mode = wait_mode();
    if mode != WaitMode::Original && frames > 0.0 {
        let [waits, ns, peak, long, timeouts] = BLOCKED.each_ref().map(|n| n.swap(0, Relaxed));
        tracing::info!(
            ?mode, frames, waits, wait_ns = ns, max_ns = peak, over_300us = long, timeout_or_fallback = timeouts,
            "hnh feed reveil (LARP_HNH_FEED_REVEIL) direct writes"
        );
    }
    let c: [u64; 6] = std::array::from_fn(|i| COUNTS[i].swap(0, Relaxed));
    if MARKS.get().is_none() {
        return;
    }
    let all = c[0] + c[2] + c[4];
    tracing::info!(
        "the fed graphics heap written in place (LARP_HEAP_DIRECT) per frame: {:.0} ranges ({:.2} MB); \
         queued instead, a copy into the stripe still pending {:.1} ({:.3} MB), \
         the stripe seen by a submission in flight {:.1} ({:.3} MB); {:.2} % in place",
        c[0] as f64 / frames,
        c[1] as f64 / 1e6 / frames,
        c[2] as f64 / frames,
        c[3] as f64 / 1e6 / frames,
        c[4] as f64 / frames,
        c[5] as f64 / 1e6 / frames,
        if all == 0 { 0.0 } else { 100.0 * c[0] as f64 / all as f64 },
    );
}

#[cfg(test)]
mod direct_wake_tests {
    use super::*;
    use std::time::{Duration, Instant};

    #[test]
    fn completion_before_registration_does_not_sleep() {
        let writing = AtomicU64::new(4);
        let parked = AtomicU64::new(0);
        finish_write(&writing, 4, &parked);
        assert_eq!(wait_until_written(&writing, &parked), 0);
        assert_eq!(parked.load(Acquire), 0);
    }

    #[test]
    fn last_writer_releases_all_waiters_after_a_partial_batch_and_spurious_wake() {
        let writing = AtomicU64::new(3);
        let parked = AtomicU64::new(0);
        let value = AtomicU64::new(0);
        std::thread::scope(|s| {
            let wait = || {
                wait_until_written(&writing, &parked);
                value.load(Relaxed)
            };
            let a = s.spawn(wait);
            let b = s.spawn(wait);
            let began = Instant::now();
            while parked.load(Acquire) != 2 && began.elapsed() < Duration::from_secs(3) {
                std::thread::sleep(Duration::from_millis(1));
            }
            let subscribers = parked.load(Acquire);
            finish_write(&writing, 2, &parked);
            crate::fence::wake_address(writing.as_ptr().cast());
            std::thread::sleep(Duration::from_millis(4));
            let premature = a.is_finished() || b.is_finished();
            value.store(42, Relaxed);
            finish_write(&writing, 1, &parked);
            assert_eq!(a.join().unwrap(), 42);
            assert_eq!(b.join().unwrap(), 42);
            assert_eq!(subscribers, 2);
            assert!(!premature);
        });
        assert_eq!(parked.load(Acquire), 0);
    }

    #[test]
    fn independent_epochs_and_a_missed_notification_recheck_the_count() {
        let writing = [AtomicU64::new(1), AtomicU64::new(2)];
        let parked = [AtomicU64::new(0), AtomicU64::new(0)];
        std::thread::scope(|s| {
            let a = s.spawn(|| wait_until_written(&writing[0], &parked[0]));
            let b = s.spawn(|| wait_until_written(&writing[1], &parked[1]));
            let began = Instant::now();
            while parked.iter().any(|n| n.load(Acquire) == 0) && began.elapsed() < Duration::from_secs(3) {
                std::thread::sleep(Duration::from_millis(1));
            }
            writing[0].store(0, Release); // Deliberately omit the wake.
            a.join().unwrap();
            let premature = b.is_finished();
            finish_write(&writing[1], 2, &parked[1]);
            b.join().unwrap();
            assert!(!premature);
        });
        assert!(parked.iter().all(|n| n.load(Acquire) == 0));
    }
}

#[cfg(test)]
mod tests {
    use super::{Marks, PENDING, SPAN, Verdict, mapped_heap_allowed, may_write};

    #[test]
    fn extending_a_staged_copy_marks_the_next_stripe_until_completion() {
        let marks = Marks::new(2 * SPAN);
        marks.sent([(0, (2 * SPAN) as u64)].into_iter(), 0);
        let at = SPAN - 6;
        let mut len = 5u64;
        marks.queued(at, at + len as usize);
        assert_eq!(marks.check(SPAN, SPAN + 1, 4, 4), Verdict::InPlace);
        let offset = super::super::extend_staged(at as u64, &mut len, 16, (SPAN - 2) as u64, 3, |a, b| marks.queued(a, b));
        assert_eq!((offset, len), (Some(4), 7));
        assert_eq!(marks.check(SPAN, SPAN + 1, 4, 4), Verdict::CopyPending);
        marks.sent([(at as u64, len)].into_iter(), 5);
        assert_eq!(marks.check(SPAN, SPAN + 1, 4, 5), Verdict::CopyPending);
        assert_eq!(marks.check(SPAN, SPAN + 1, 5, 5), Verdict::InPlace);
    }

    #[test]
    fn a_pending_copy_keeps_the_stripe_queued() {
        // Copy cut by submission 10; 9 finished: not yet run.
        assert!(!may_write(10, 0, 9, 9));
        assert!(!may_write(10, 0, 9, 12));
        // 10 finished: the copy has run.
        assert!(may_write(10, 0, 10, 12));
        // Not cut yet: never landed, whatever has finished.
        assert!(!may_write(PENDING, 0, u64::MAX - 1, u64::MAX - 1));
    }

    #[test]
    fn a_submission_in_flight_that_sees_the_stripe_keeps_it_queued() {
        // Written in place for submission 7, which is cut (7) and not finished (6).
        assert!(!may_write(0, 7, 6, 7));
        // Not yet cut (waiting in submit-ahead's line, say): more writes for it are fine.
        assert!(may_write(0, 7, 6, 6));
        // Finished: fine.
        assert!(may_write(0, 7, 7, 9));
    }

    #[test]
    fn untouched_stripes_are_written_in_place() {
        assert!(may_write(0, 0, 0, 0));
        assert!(may_write(3, 2, 5, 8));
    }

    #[test]
    fn a_copy_not_cut_yet_holds_past_finished_submissions() {
        let m = Marks::new(4 * SPAN);
        m.sent([(0, 4 * SPAN as u64)].into_iter(), 10);
        m.queued(SPAN + 5, SPAN + 9);
        assert_eq!(m.check(SPAN, SPAN + 16, 11, 11), Verdict::CopyPending);
        assert_eq!(m.check(0, 16, 11, 11), Verdict::InPlace);
        m.sent([((SPAN + 5) as u64, 4)].into_iter(), 12);
        assert_eq!(m.check(SPAN, SPAN + 16, 11, 12), Verdict::CopyPending);
        assert_eq!(m.check(SPAN, SPAN + 16, 12, 12), Verdict::InPlace);
        // A range over two stripes is held by either.
        assert_eq!(m.check(SPAN - 4, SPAN + 4, 11, 12), Verdict::CopyPending);
    }

    #[test]
    fn the_first_fill_holds_every_stripe_until_it_has_run() {
        let m = Marks::new(3 * SPAN + 1);
        assert_eq!(m.check(0, 1, 50, 50), Verdict::CopyPending);
        assert_eq!(m.check(3 * SPAN, 3 * SPAN + 1, 50, 50), Verdict::CopyPending);
        m.sent([(0, (3 * SPAN + 1) as u64)].into_iter(), 51);
        assert_eq!(m.check(0, 3 * SPAN + 1, 50, 51), Verdict::CopyPending);
        assert_eq!(m.check(0, 3 * SPAN + 1, 51, 51), Verdict::InPlace);
        // Past the heap: not in place.
        assert_eq!(m.check(4 * SPAN, 4 * SPAN + 1, 51, 51), Verdict::CopyPending);
    }

    #[test]
    fn a_write_in_place_holds_its_stripe_while_its_first_viewer_runs() {
        let m = Marks::new(2 * SPAN);
        m.sent([(0, 2 * SPAN as u64)].into_iter(), 1);
        // Written with submissions cut up to 7: 8 sees it first.
        m.wrote(10, 20, 7);
        // 8 not cut (its call waits in submit-ahead's line): still in place.
        assert_eq!(m.check(0, 30, 7, 7), Verdict::InPlace);
        // 8 cut and running: queued.
        assert_eq!(m.check(0, 30, 7, 8), Verdict::InFlight);
        // The other stripe is free.
        assert_eq!(m.check(SPAN, SPAN + 30, 7, 8), Verdict::InPlace);
        // 8 finished.
        assert_eq!(m.check(0, 30, 8, 9), Verdict::InPlace);
        // A copy queued meanwhile wins over the in-flight reason.
        m.wrote(10, 20, 9);
        m.queued(0, 4);
        assert_eq!(m.check(0, 30, 9, 10), Verdict::CopyPending);
    }

    #[test]
    fn the_first_viewer_is_the_queued_copys_submission_under_submit_ahead() {
        let m = Marks::new(SPAN);
        let mut x = 0x2545_F491_4F6C_DD1Du64;
        let (mut cut, mut calls) = (0u64, 0u64);
        let mut line: std::collections::VecDeque<u64> = std::collections::VecDeque::new();
        let mut waiting: Vec<(u64, Option<u64>)> = Vec::new();
        let mut seen_by_waiting_call = 0;
        for _ in 0..20_000 {
            x ^= x << 13;
            x ^= x >> 7;
            x ^= x << 17;
            match x % 7 {
                0 | 1 => {
                    calls += 1;
                    line.push_back(calls);
                }
                2..=4 if !line.is_empty() || x.is_multiple_of(5) => {
                    let call = line.pop_front();
                    cut += 1;
                    for (marked, oldest) in waiting.drain(..) {
                        assert_eq!(marked, cut, "the queued copy would go with cut {cut}");
                        if oldest.is_some() {
                            assert_eq!(call, oldest, "a call made before the write gets its bytes");
                            seen_by_waiting_call += 1;
                        }
                    }
                }
                _ => {
                    m.wrote(0, 8, cut);
                    waiting.push((m.direct[0].load(std::sync::atomic::Ordering::Relaxed), line.front().copied()));
                }
            }
        }
        assert!(seen_by_waiting_call > 0);
    }

    #[test]
    fn direct_is_opt_in_by_default() {
        assert!(!super::requested(None));
        for value in ["auto", "1", "on", " TRUE "] {
            assert!(super::requested(Some(value)), "{value}");
        }
        for value in ["0", "off", " false ", "OFF", "unknown"] {
            assert!(!super::requested(Some(value)), "{value}");
        }
    }

    #[test]
    fn no_upload_heaps_falls_back_to_the_copy_queue() {
        assert!(!mapped_heap_allowed(false));
        assert!(mapped_heap_allowed(true));
    }

    #[test]
    fn post_cut_window_and_epoch_wait() {
        use std::sync::atomic::Ordering::Relaxed;
        // P0: CUT past EXECUTED reads as post-cut until the execute fires.
        // (Kept in one test so no other test can interleave on the globals.)
        let cut = super::CUT.load(Relaxed).max(super::EXECUTED.load(Relaxed)) + 1;
        super::cut_locked(cut);
        assert!(super::post_cut(), "a cut without an execute must read as post-cut");
        super::executed(cut);
        assert!(!super::post_cut(), "the execute must close the window");
        // P2: the shared epoch carries an in-flight write past a cut: the
        // cut's waited epoch is the entered one, and its wait blocks until
        // the bytes land. (This is the exact pattern `objdirect::written`
        // and `heapfeed::cut` use.)
        let epoch = super::writing(1);
        let waited = super::cut_locked(super::CUT.load(Relaxed) + 1);
        assert_eq!(waited, epoch);
        std::thread::scope(|s| {
            let waiter = s.spawn(|| super::wait_written(waited));
            std::thread::sleep(std::time::Duration::from_millis(20));
            assert!(!waiter.is_finished(), "the cut must wait for the entered write's bytes");
            super::written(epoch, 1);
            waiter.join().unwrap();
        });
        // Leave no trace: close the second cut's window again.
        super::executed(super::CUT.load(Relaxed));
        assert!(!super::post_cut());
    }

    /// HNH build (K1): `LARP_HNH_ATTENTE_DIRECTE`. On counts, registries and
    /// meters of their own, never the globals the test above uses, but for
    /// the last test (the build's own path, whose totals only grow).
    mod hnh_attente {
        use std::sync::Mutex;
        use std::sync::atomic::Ordering::{Acquire, Relaxed, Release, SeqCst};
        use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize};
        use std::time::{Duration, Instant};

        use super::super::{Ended, Meter, SWITCH, Stage, attente_directe, land, park_on};
        use super::super::{JOURNAL, REPORT_MS, Waits, journal, report_text};
        use super::super::{parse_switch, wait_backoff, wait_parked};

        /// Long enough that only a wake can end a park in time: a lost wake
        /// would show as a wait this long.
        const NEVER_MS: u32 = 10_000;

        /// Waits, 10 s at most, for the test's own threads to get there.
        fn wait_until(what: impl Fn() -> bool) {
            let start = Instant::now();
            while !what() {
                let late = start.elapsed() >= Duration::from_secs(10);
                assert!(!late, "the test's own threads never got there");
                std::thread::yield_now();
            }
        }

        #[test]
        fn switch_words() {
            assert_eq!(parse_switch(None), Some(false));
            for raw in ["", "0", "off", " OFF ", "false", "no"] {
                assert_eq!(parse_switch(Some(raw)), Some(false), "{raw:?}");
            }
            for raw in ["1", "on", "On", "true", " yes "] {
                assert_eq!(parse_switch(Some(raw)), Some(true), "{raw:?}");
            }
            for raw in ["2", "oui", "1 1"] {
                assert_eq!(parse_switch(Some(raw)), None, "{raw:?}");
            }
        }

        #[test]
        fn off_unless_set() {
            let raw = std::env::var(SWITCH).ok();
            assert_eq!(attente_directe(), parse_switch(raw.as_deref()).unwrap_or(false));
            if raw.is_none() {
                assert!(!attente_directe(), "off by default");
            }
        }

        #[test]
        fn off_lands_and_waits_as_vodka_does() {
            // Switch off: a plain decrement, never a wake, even with a cut registered.
            let parked = AtomicUsize::new(1);
            let writing = AtomicU64::new(3);
            land(&writing, 2, false, &parked, |_| panic!("off never wakes"));
            land(&writing, 1, false, &parked, |_| panic!("off never wakes"));
            assert_eq!(writing.load(SeqCst), 0);
            // VODKA's wait: back only once the count is zero, past its spin
            // and yields (30 ms), and it never registers.
            let writing = AtomicU64::new(1);
            let landed = AtomicBool::new(false);
            std::thread::scope(|s| {
                let cut = s.spawn(|| {
                    let ended = wait_backoff(&writing);
                    (ended, landed.load(Relaxed))
                });
                std::thread::sleep(Duration::from_millis(30));
                assert_eq!(parked.load(SeqCst), 1);
                landed.store(true, Relaxed);
                land(&writing, 1, false, &parked, |_| panic!("off never wakes"));
                let (ended, seen) = cut.join().unwrap();
                assert!(seen, "back before the write landed");
                let vodkas = matches!(ended, Ended::Yield | Ended::Last { rescued: false });
                assert!(vodkas, "{ended:?}");
            });
        }

        #[test]
        fn only_the_last_writer_wakes_a_parked_cut() {
            let parked = AtomicUsize::new(1);
            let writing = AtomicU64::new(5);
            // A heap announcement's three ranges, then two closes.
            land(&writing, 3, true, &parked, |_| panic!("two writes still landing"));
            land(&writing, 1, true, &parked, |_| panic!("one write still landing"));
            let mut woke = None;
            land(&writing, 1, true, &parked, |at| woke = Some(at));
            assert_eq!(woke, Some(writing.as_ptr().cast_const().cast()));
            // Nobody parked: the last writer calls nothing.
            parked.store(0, SeqCst);
            writing.store(2, SeqCst);
            land(&writing, 2, true, &parked, |_| panic!("no cut is parked"));
            assert_eq!(writing.load(SeqCst), 0);
        }

        #[test]
        fn a_parked_cut_waits_for_every_writer_and_the_last_one_wakes_it() {
            const WRITERS: u64 = 4;
            let parked = AtomicUsize::new(0);
            let writing = AtomicU64::new(WRITERS);
            let landed = AtomicU64::new(0);
            let last_ns = AtomicU64::new(0);
            let start = Instant::now();
            std::thread::scope(|s| {
                let cut = s.spawn(|| {
                    let ended = wait_parked(&writing, &parked, 0, 0, NEVER_MS, park_on);
                    (ended, landed.load(Relaxed), start.elapsed())
                });
                wait_until(|| parked.load(SeqCst) == 1);
                for t in 0..WRITERS {
                    let (writing, parked, landed, last_ns) = (&writing, &parked, &landed, &last_ns);
                    s.spawn(move || {
                        std::thread::sleep(Duration::from_millis(5 + 5 * t));
                        landed.fetch_add(1, Relaxed);
                        last_ns.fetch_max(start.elapsed().as_nanos() as u64, Relaxed);
                        land(writing, 1, true, parked, crate::fence::wake_address);
                    });
                }
                let (ended, seen, back) = cut.join().unwrap();
                assert_eq!(ended, Ended::Last { rescued: false });
                assert_eq!(seen, WRITERS, "back before every write landed");
                let late = back.saturating_sub(Duration::from_nanos(last_ns.load(Relaxed)));
                // Far under the 10 s limit: the wake ended the park.
                assert!(late < Duration::from_secs(5), "back {late:?} after the last write");
            });
            assert_eq!(parked.load(SeqCst), 0);
        }

        #[test]
        fn two_cuts_parked_on_one_count_go_on_together_and_not_before() {
            let parked = AtomicUsize::new(0);
            let writing = AtomicU64::new(2);
            let landed = AtomicU64::new(0);
            std::thread::scope(|s| {
                let cut = || {
                    let ended = wait_parked(&writing, &parked, 0, 0, NEVER_MS, park_on);
                    (ended, landed.load(Relaxed))
                };
                let (a, b) = (s.spawn(cut), s.spawn(cut));
                wait_until(|| parked.load(SeqCst) == 2);
                landed.fetch_add(1, Relaxed);
                land(&writing, 1, true, &parked, crate::fence::wake_address);
                // A stray wake must not let them through with a write still landing.
                crate::fence::wake_address(writing.as_ptr().cast_const().cast());
                std::thread::sleep(Duration::from_millis(20));
                let gone = a.is_finished() || b.is_finished();
                assert!(!gone, "a cut went on with a write still landing");
                assert_eq!(parked.load(SeqCst), 2);
                landed.fetch_add(1, Relaxed);
                land(&writing, 1, true, &parked, crate::fence::wake_address);
                assert_eq!(a.join().unwrap(), (Ended::Last { rescued: false }, 2));
                assert_eq!(b.join().unwrap(), (Ended::Last { rescued: false }, 2));
            });
            assert_eq!(parked.load(SeqCst), 0);
        }

        #[test]
        fn a_lost_wake_costs_one_time_limit_and_never_blocks_the_cut() {
            let parked = AtomicUsize::new(0);
            // A park that only ever reaches its time limit: every wake is lost.
            let writing = AtomicU64::new(1);
            let parks = AtomicU64::new(0);
            std::thread::scope(|s| {
                let cut = s.spawn(|| {
                    wait_parked(&writing, &parked, 0, 0, 1, |_, _, _| {
                        parks.fetch_add(1, Relaxed);
                        std::thread::yield_now();
                        false
                    })
                });
                wait_until(|| parks.load(Relaxed) > 0);
                land(&writing, 1, true, &parked, |_| {});
                assert_eq!(cut.join().unwrap(), Ended::Last { rescued: true });
            });
            // The same on VODKA's address wait: its 1 ms limit ends the park.
            let writing = AtomicU64::new(1);
            std::thread::scope(|s| {
                let cut = s.spawn(|| {
                    let ended = wait_parked(&writing, &parked, 0, 0, 1, park_on);
                    (ended, Instant::now())
                });
                wait_until(|| parked.load(SeqCst) == 1);
                std::thread::sleep(Duration::from_millis(10));
                let lost = Instant::now();
                land(&writing, 1, true, &parked, |_| {});
                let (ended, back) = cut.join().unwrap();
                assert!(matches!(ended, Ended::Last { .. }), "{ended:?}");
                let late = back.duration_since(lost);
                assert!(late < Duration::from_secs(2), "a lost wake held the cut {late:?}");
            });
            assert_eq!(parked.load(SeqCst), 0);
        }

        #[test]
        fn stress_writers_and_a_cut_never_early_never_a_lost_wake() {
            const WRITERS: usize = 8;
            const EACH: usize = 2_000;
            const LEN: usize = 16 << 10;
            // The feed's lock with the writes decided since the last cut, the
            // epoch, and its two counts, as `writing` and `cut_locked` use them.
            let feed = Mutex::new(Vec::<usize>::new());
            let epoch = AtomicU64::new(0);
            let counts = [AtomicU64::new(0), AtomicU64::new(0)];
            let parked = AtomicUsize::new(0);
            let landed: Vec<AtomicBool> =
                (0..WRITERS * EACH).map(|_| AtomicBool::new(false)).collect();
            let meter = Meter::new();
            let stop = AtomicBool::new(false);
            let checked = std::thread::scope(|s| {
                let writers: Vec<_> = (0..WRITERS)
                    .map(|t| {
                        let (feed, epoch, counts) = (&feed, &epoch, &counts);
                        let (parked, landed) = (&parked, &landed);
                        s.spawn(move || {
                            let mut bytes = vec![0u8; LEN];
                            for i in 0..EACH {
                                let id = t * EACH + i;
                                let e = {
                                    let mut decided = feed.lock().unwrap();
                                    let e = epoch.load(Relaxed);
                                    counts[(e & 1) as usize].fetch_add(1, Release);
                                    decided.push(id);
                                    e
                                };
                                // The bytes with the lock let go; now and then a slow one.
                                bytes.fill(i as u8);
                                std::hint::black_box(&mut bytes);
                                if i % 97 == 0 {
                                    std::thread::sleep(Duration::from_micros(300));
                                } else if i % 13 == 0 {
                                    std::thread::yield_now();
                                }
                                landed[id].store(true, Relaxed);
                                let count = &counts[(e & 1) as usize];
                                land(count, 1, true, parked, crate::fence::wake_address);
                            }
                        })
                    })
                    .collect();
                // One cut at a time, as under the submission lock; a short
                // spin and no yields, so that it parks often.
                let cut = s.spawn(|| {
                    let mut checked = 0usize;
                    loop {
                        let last_round = stop.load(Acquire);
                        let (e, decided) = {
                            let mut decided = feed.lock().unwrap();
                            (epoch.fetch_add(1, Relaxed), std::mem::take(&mut *decided))
                        };
                        let since = Instant::now();
                        let count = &counts[(e & 1) as usize];
                        let ended = wait_parked(count, &parked, 16, 0, NEVER_MS, park_on);
                        meter.waited(since.elapsed(), ended);
                        for &id in &decided {
                            assert!(landed[id].load(Relaxed), "went on before write {id} landed");
                        }
                        checked += decided.len();
                        if last_round {
                            break checked;
                        }
                    }
                });
                for w in writers {
                    w.join().unwrap();
                }
                stop.store(true, Release);
                cut.join().unwrap()
            });
            assert_eq!(checked, WRITERS * EACH);
            let m = meter.read();
            assert!(m.last.count > 0, "the cut never parked: the wake was not exercised");
            assert!(m.last.ns <= m.wait_ns);
            assert_eq!(m.rescued, 0, "a park ended by its time limit: a wake was lost");
            assert!(m.longest_ns < 5_000_000_000, "a cut waited {} ms", m.longest_ns / 1_000_000);
            assert_eq!(parked.load(SeqCst), 0);
        }

        #[test]
        fn the_meter_adds_up() {
            let m = Meter::new();
            for _ in 0..5 {
                m.called();
            }
            m.waited(Duration::from_micros(20), Ended::Spin);
            m.waited(Duration::from_micros(200), Ended::Yield);
            m.waited(Duration::from_micros(500), Ended::Last { rescued: false });
            m.waited(Duration::from_micros(1_500), Ended::Last { rescued: true });
            let w = m.read();
            assert_eq!(
                (w.calls, w.waits, w.wait_ns, w.longest_ns, w.over_0_3_ms, w.rescued),
                (5, 4, 2_220_000, 1_500_000, 2, 1)
            );
            assert_eq!(w.spin, Stage { count: 1, ns: 20_000 });
            assert_eq!(w.yields, Stage { count: 1, ns: 200_000 });
            assert_eq!(w.last, Stage { count: 2, ns: 2_000_000 });
        }

        #[test]
        fn the_builds_wait_is_counted() {
            // The globals: another test's writes may share the epoch, so
            // only growth is asserted. The write here lands after 5 ms.
            let before = super::super::waits();
            let epoch = super::super::writing(1);
            std::thread::scope(|s| {
                s.spawn(|| {
                    std::thread::sleep(Duration::from_millis(5));
                    super::super::written(epoch, 1);
                });
                super::super::wait_written(epoch);
            });
            let after = super::super::waits();
            assert!(after.calls > before.calls);
            assert!(after.waits > before.waits, "a wait for a write still landing is counted");
            assert!(after.wait_ns - before.wait_ns >= 1_000_000, "with its time");
        }

        #[test]
        fn journal_off_unless_set() {
            let raw = std::env::var(JOURNAL).ok();
            assert_eq!(journal(), parse_switch(raw.as_deref()).unwrap_or(false));
            if raw.is_none() {
                assert!(!journal(), "off by default");
            }
        }

        #[test]
        fn the_journal_says_its_period_once() {
            let m = Meter::new();
            assert_eq!(m.due_report(REPORT_MS - 1, false), None, "not before a period");
            m.called();
            m.waited(Duration::from_micros(400), Ended::Yield);
            let first = m.due_report(REPORT_MS, false).expect("due after a period");
            assert!(first.contains("the last 10.0 s: mode=vodka calls=1 waits=1 "), "{first}");
            assert!(first.contains("over_0_3_ms=1 over_pct=100.00 longest_ms=0.400 "), "{first}");
            assert_eq!(m.due_report(REPORT_MS + 1, true), None, "one line a period");
            for _ in 0..4 {
                m.called();
            }
            m.waited(Duration::from_micros(100), Ended::Spin);
            let second = m.due_report(2 * REPORT_MS + 500, true).expect("due again");
            // Only what came after the first line, the longest included.
            assert!(second.contains("the last 10.5 s: mode=parked calls=4 waits=1 "), "{second}");
            assert!(second.contains("over_0_3_ms=0 over_pct=0.00 longest_ms=0.100 "), "{second}");
            assert!(second.ends_with("spin=1:0.10ms yields=0:0.00ms last=0:0.00ms rescued=0"));
        }

        #[test]
        fn the_journals_line_reads_the_difference() {
            let before = Waits {
                calls: 10,
                waits: 4,
                wait_ns: 1_000_000,
                longest_ns: 900_000,
                over_0_3_ms: 1,
                spin: Stage { count: 2, ns: 10_000 },
                yields: Stage { count: 1, ns: 90_000 },
                last: Stage { count: 1, ns: 900_000 },
                rescued: 0,
            };
            let now = Waits {
                calls: 210,
                waits: 8,
                wait_ns: 3_500_000,
                longest_ns: 1_600_000,
                over_0_3_ms: 3,
                spin: Stage { count: 3, ns: 20_000 },
                yields: Stage { count: 2, ns: 180_000 },
                last: Stage { count: 3, ns: 3_300_000 },
                rescued: 1,
            };
            assert_eq!(
                report_text(&before, &now, 1_600_000, 10.0, true),
                "the cut's waits for writes in place, the last 10.0 s: mode=parked calls=200 \
                 waits=4 wait_ms=2.50 over_0_3_ms=2 over_pct=1.00 longest_ms=1.600 \
                 spin=1:0.01ms yields=1:0.09ms last=2:2.40ms rescued=1"
            );
        }
    }
}

mod c29_marks;
mod c29_upload;

/// Caller owns FEED from pending flush through write registration.
/// Do not publish a partial claim on a multi-stripe range.
#[inline]
pub(super) fn claim(
    from: usize,
    to: usize,
    stats: &mut (u64, u64),
    local: Option<&mut super::c30_upload::Meter>,
) -> bool {
    // A local accumulator exists only for a mapped, active UPLOAD feed.
    if (local.is_none() && !crate::c29_flow::active("UPLOAD")) || !c29_upload::single(from, to) {
        if !may(from, to) { return false; }
        wrote(from, to);
        return true;
    }
    let Some(m) = MARKS.get() else { return false };
    let s = from / SPAN;
    if let Some(local) = local {
        // CUT cannot change while this mapped feed is locked. EXECUTED
        // and FINISHED are still sampled afresh for every announcement.
        let cut = CUT.load(Acquire);
        return claim_local(m, s, (to - from) as u64, cut, EXECUTED.load(Acquire), crate::host::finished, stats, local);
    }
    let verdict = if post_cut() {
        Verdict::InFlight
    } else if let (Some(c), Some(d)) = (m.copy.get(s), m.direct.get(s)) {
        c29_upload::commit(c, d, crate::host::finished(), CUT.load(Relaxed), stats)
    } else {
        Verdict::CopyPending
    };
    let bytes = (to - from) as u64;
    if !count_verdict(verdict, bytes) { return false; }
    COUNTS[0].fetch_add(1, Relaxed);
    COUNTS[1].fetch_add(bytes, Relaxed);
    true
}

#[inline]
fn claim_local(
    marks: &Marks,
    stripe: usize,
    bytes: u64,
    cut: u64,
    executed: u64,
    finished: impl FnOnce() -> u64,
    stats: &mut (u64, u64),
    local: &mut super::c30_upload::Meter,
) -> bool {
    let verdict = if cut != executed {
        Verdict::InFlight
    } else if let (Some(c), Some(d)) = (marks.copy.get(stripe), marks.direct.get(stripe)) {
        c29_upload::commit(c, d, finished(), cut, stats)
    } else {
        Verdict::CopyPending
    };
    let slot = match verdict {
        Verdict::InPlace => 0,
        Verdict::CopyPending => 2,
        Verdict::InFlight => 4,
    };
    local.decision(slot, bytes);
    verdict == Verdict::InPlace
}

#[cfg(test)]
mod c30_tests {
    use super::*;
    use super::super::c30_upload::Meter;

    #[test]
    fn c30_upload_cut_gate_and_invalid_ranges_do_not_touch_marks() {
        let marks = Marks::new(SPAN);
        marks.sent([(0, 1)].into_iter(), 0);
        let mut stats = (0, 0);
        let mut meter = Meter::default();
        for (stripe, cut, executed) in [(0, 3, 2), (0, 2, 3), (1, 3, 3)] {
            assert!(!claim_local(&marks, stripe, 23, cut, executed,
                || panic!("not eligible"), &mut stats, &mut meter));
        }
        assert_eq!(marks.direct[0].load(Relaxed), 0);
        assert_eq!(stats, (0, 0));
        let events = [const { AtomicU64::new(0) }; super::super::EVENTS * 2 + 6];
        let counters = [const { AtomicU64::new(0) }; 6];
        meter.publish(&events, &counters);
        assert_eq!(counters.each_ref().map(|n| n.load(Relaxed)), [0, 0, 1, 23, 2, 46]);
    }

    #[test]
    fn c30_upload_interleaved_announcements_match_rc3() {
        let marks = Marks::new(4 * SPAN);
        let reference = Marks::new(4 * SPAN);
        let mut totals = (0, 0);
        let mut expected = (0, 0);
        let mut meter = Meter::default();
        for i in 0..16_384usize {
            let stripe = i % 4;
            let from = stripe * SPAN;
            let cut = (i / 91) as u64;
            let executed = if i % 13 == 0 { cut.saturating_sub(1) } else { cut };
            let done = cut.saturating_sub((i % 3) as u64);
            for m in [&marks, &reference] {
                if i % 19 == 0 { m.queued(from, from + 1); }
                if i % 23 == 0 { m.sent([(from as u64, 1)].into_iter(), cut); }
            }
            let verdict = if executed != cut {
                Verdict::InFlight
            } else {
                c29_upload::commit(&reference.copy[stripe], &reference.direct[stripe], done, cut, &mut expected)
            };
            let fast = claim_local(&marks, stripe, 1, cut, executed, || done, &mut totals, &mut meter);
            assert_eq!(fast, verdict == Verdict::InPlace);
            assert_eq!(totals, expected);
            assert_eq!(marks.direct[stripe].load(Relaxed), reference.direct[stripe].load(Relaxed));
            assert_eq!(marks.copy[stripe].load(Relaxed), reference.copy[stripe].load(Relaxed));
        }
        assert!(totals.0 > totals.1 && totals.1 > 0);
    }
}
