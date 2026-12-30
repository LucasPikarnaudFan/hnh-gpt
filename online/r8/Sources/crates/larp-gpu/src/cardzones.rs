//! Where the card's time goes: as zones in the profiler (builds that are
//! its client, `larp_tracy::ON`), and in any build with
//! `LARP_CARD_TIMES` set as sums by what ran, printed with the frame
//! line ([`report`]). Nothing otherwise.
//!
//! A host list recorded while a profiler is connected, or with the sums
//! on, takes a timestamp
//! of the card's clock at its start ([`START`]) and wherever the work
//! recorded into it becomes another kind ([`mark`]): draws into another set of targets, dispatches of
//! another program, work of the layer's own, the title's next render
//! phase ([`title_records`]). Each of these places ends the host's render
//! pass anyway, or follows a call that did. The list's close takes the last
//! one and copies them all into a buffer of the list's that stays mapped.
//!
//! Nothing waits for them. When the list's flight lands
//! ([`landed`], the thread that lands flights) the values are there, and
//! each stretch between two of them goes to the profiler as a zone on the
//! row of the host queue that ran the list, inside a zone for the title's
//! phase where one was named.
//!
//! What a zone's length is: the time between two timestamps on one queue.
//! The card runs both queues at once, so a zone holds whatever the other
//! queue's work took from it.
//! A list holds at most [`limit`] marks; what it records past them is in
//! the last zone.
//!
//! The layer's own lists, those no title list is recorded into, take
//! timestamps the same way ([`layer`]): each is one kind of work under a
//! name of its own, its first timestamp at its start, the last at its
//! close ([`layer_close`]). They are the sends ahead of a submission's
//! lists on the graphics queue (uploads into texture objects, the texture
//! events' uploads, readback objects' bytes,
//! card copies brought up to date, copies between card copies), and among
//! its lists on its queue the title's waits recorded again, the state
//! preludes, the copies back behind the lists, the compare of card copies,
//! and the present's copy. Their marks are kept on the thread that
//! prepares the submission ([`LAYERS`]) and go with its flight
//! ([`layers_sent`]), whose landing lands them in the order the queues ran
//! them ([`layers_landed`]). The time between two lists' zones on a queue
//! is the card idle, or lists that take no timestamps: the copy queue's
//! (below), those of the layer's that are no flight's (the relay's fetch of card
//! copies' pieces, frame generation's), and every list of a submission
//! that was waited for at once, which lands nothing.
//!
//! The copy queue's lists take none. Its timestamps are a query heap of
//! their own kind, and under vkd3d-proton the copy queue is the card's
//! transfer-only queue family where it has one (`device.c`,
//! `VKD3D_QUEUE_FAMILY_TRANSFER`), while the runtime resets and reads a
//! timestamp heap with `vkCmdResetQueryPool` and
//! `vkCmdCopyQueryPoolResults` in the list's own command buffer
//! (`command.c`, `d3d12_command_list_EndQuery`, `_ResolveQueryData`),
//! commands Vulkan allows on graphics and compute queues only. With them
//! on the copy queue's lists the card stopped at the third frame on the
//! NVIDIA driver. What the copy queue costs the host queues is in the time
//! their submissions stand behind a wait for it ([`behind`]).
//!
//! The sums (`LARP_CARD_TIMES`, [`times`]): each stretch between two
//! timestamps is added to its mark's name when the list lands, by queue, and
//! the frame line is followed by the heaviest forty. Dispatches go under
//! their program, and with the sums on so do draws, under their pipeline's
//! programs (not their set of targets, the profiler's coarser zones): a
//! timestamp wherever the draws change pipeline. Under vkd3d-proton that
//! does not end its render pass: a timestamp whose index the list has not
//! used yet is written inside the open pass, its reset moved to the list's
//! start (`d3d12_command_list_EndQuery`). A stretch runs to the
//! next mark, so it holds what the title recorded after the work it is
//! named for (clears, copies, barriers) and the layer's own work there.
//! Marks a full list could not take are counted ([`FULL`]): their work is
//! in the stretch of the list's last mark. With the sums on, the time
//! between the end of one list and the start of the next on a queue goes
//! there too ([`BETWEEN`], [`between`]): what no timestamp accounts for.
//! It is told apart by how the next list came to the queue ([`sending`]):
//! between two lists of one submission, which the queue had together;
//! before a submission's first list, the part before the submission was
//! sent, where the queue had nothing to run, and the part after, where it
//! had the list and did not begin it, by the waits the queue was told to
//! make ahead of the submission ([`behind`]: for the copy queue's fence,
//! the other queue's, the relay's fetch), with how long the submission
//! had been sent when the list ahead of it ended: one sent long before
//! did not stand for work that was sent just ahead of it. What else stands where the queue
//! had the list: lists that take no timestamps, the host's own step from
//! one list to the next, and the read-back of the list before, which is
//! behind its last timestamp. That last is measured: one
//! close in [`PROBE_EVERY`] reads its timestamps back twice with a
//! timestamp between, and the report scales what the first took.
//!
//! HNH build (13 Dec. 2026, task 132), the sums sampled:
//! `LARP_CARD_TIMES=echantillon:<N>` sums one frame in N and nothing on the
//! others ([`state`]). The frame that begins at every N-th present is
//! measured as a whole frame is with the sums on: a list taken into use
//! (`reset`) while it runs takes timestamps until its close, wherever its
//! close and its landing fall; one taken into use at any other time takes
//! none ([`SKIPPED`]), and neither do the layer's own lists outside the
//! measured frame and the few after it ([`SAMPLE_TAIL`]), while its lists
//! are still sent and landing. The report waits for those, and divides by
//! the frames measured. The time between lists is counted between two
//! measured lists of one sample that ran one after the other on their
//! queue ([`CHAINS`]): a list with work and no timestamps between them
//! leaves that stretch out, and the report counts those. The other
//! values, and none, are VODKA's, unchanged.
//!
//! After the review of 6ae4b767: the hitch line of the measured frame and
//! of its tail says ` card_sample=1` ([`hitch_mark`]); in the tail a send
//! does not ask the card for its clock ([`tail_clock`]); the title's fence
//! signals are followed no further than the tail
//! (`crate::framewaits::forget_pending`); a title list taken into use
//! again without timestamps gives its own back for the next measured one
//! ([`SPARE_STAMPS`]), each a 64 KiB read-back ([`limit`]).
//!
//! HNH build (13 Dec. 2026, OS-10), with the sums sampled and
//! `LARP_HNH_OS10=<k>` ([`os10_of`]): each sample is [`MODES`] frames in a
//! row, one of each kind ([`mode_of`], in an order that turns from one
//! sample to the next): dense, the sums as above; sparse, a list's first
//! and last timestamps only; after, as sparse with `k` full barriers behind
//! each title barrier call that does not already wait for all
//! (`crate::barriers`, [`os10_adds`]); between, as sparse with a
//! full barrier at every [`BETWEEN_EVERY`]-th change of kind in a list
//! ([`os10_change`]); at most [`ADDED_MOST`] added a frame ([`os10_room`]),
//! and those of a list folded away not counted ([`os10_folded`]). The
//! first sample begins at the `N`-th frame ([`sample_state`]). Only the
//! dense one is summed by kind and between
//! lists, and is the frame the other sums count ([`times`]). Per kind the
//! report adds the lists' time, their timestamps, the title's barrier calls
//! by scope and the barriers added, and the dense frames' kinds by genre
//! ([`os10_report`]): dense less sparse is what the timestamps cost, after
//! and between less sparse what a full barrier costs. Unset: VODKA's and
//! the sampled sums', unchanged.

use crate::host::HostList;
pub(crate) mod c21_submit;
mod c23_familles;
pub mod hnh_etapes;
mod hnh_fonctions;
mod hnh_frise;
mod hnh_points;
mod hnh_regles;
#[doc(hidden)]
pub fn c23_check() -> (bool,bool,bool) {
    crate::c23_gate::poll();
    (crate::c23_gate::active(),crate::c23_chain::enabled(),c23_familles::Report::begin(1,true).is_some())
}
pub(crate) fn c21_tracking() -> bool { c21_submit::enabled() && noted() }
pub(crate) fn c21_id() -> u64 { SENT.get().submission }
use std::borrow::Cow;
use std::cell::{Cell, RefCell};
use std::sync::atomic::{AtomicU8, AtomicU32, AtomicU64, Ordering};
use std::sync::{Mutex, OnceLock};
use windows::Win32::Graphics::Direct3D12::{
    D3D12_HEAP_FLAG_NONE, D3D12_HEAP_PROPERTIES, D3D12_HEAP_TYPE_READBACK, D3D12_QUERY_HEAP_DESC,
    D3D12_QUERY_HEAP_TYPE_TIMESTAMP, D3D12_QUERY_TYPE_TIMESTAMP, D3D12_RESOURCE_DESC, D3D12_RESOURCE_DIMENSION_BUFFER,
    D3D12_RESOURCE_STATE_COPY_DEST, D3D12_TEXTURE_LAYOUT_ROW_MAJOR, ID3D12GraphicsCommandList, ID3D12QueryHeap,
    ID3D12Resource,
};
use windows::Win32::Graphics::Dxgi::Common::DXGI_SAMPLE_DESC;
use windows::core::Interface;

/// The mark at the start of a list ([`own`]): what the title records before
/// its first draw or dispatch there (clears, copies, barriers).
pub(crate) const START: &str = "list start, before a draw or dispatch";

/// [`state`]: `LARP_CARD_TIMES` not read yet.
const UNREAD: u8 = 0;
/// [`state`]: unset, empty, 0 (or not Unicode): nothing is summed.
const OFF: u8 = 1;
/// [`state`]: any other value but `echantillon:<N>` (N > 1): every frame
/// is summed, as in VODKA.
const EVERY_FRAME: u8 = 2;
/// [`state`], `echantillon:<N>` (HNH): between two measured frames.
const SAMPLE_REST: u8 = 3;
/// [`state`], sampled: the frame being made is measured.
const SAMPLE_ON: u8 = 4;
/// [`state`], sampled: the [`TAIL`] frames after a measured one. Its lists
/// are still sent and landing: their sends are noted, the layer's own
/// lists are tracked (without timestamps), and the report waits.
const SAMPLE_TAIL: u8 = 5;

/// How the card's time is summed in this run, and in the sampled mode
/// where the frame now made stands (`UNREAD` .. `SAMPLE_TAIL`). One
/// relaxed load, as cheap as the `OnceLock` it replaces.
static STATE: AtomicU8 = AtomicU8::new(UNREAD);

/// Sampled: one frame in this many is measured (2 or more).
static EVERY: AtomicU64 = AtomicU64::new(0);

/// Sampled: the frames after a measured one in [`SAMPLE_TAIL`] (fewer
/// when one in so few is measured that the next would begin in them).
const TAIL: u64 = 6;

/// `echantillon:<N>` without a number that can be read: one in this many
/// (at most one frame in 600 lands in the 1 % low a game is judged by).
const EVERY_DEFAULT: u64 = 600;

/// The most frames that may stand between two measured ones.
const EVERY_MOST: u64 = 1_000_000;

#[inline(always)]
fn state() -> u8 {
    match STATE.load(Ordering::Relaxed) {
        UNREAD => state_init(),
        s => s,
    }
}

#[cold]
#[inline(never)]
fn state_init() -> u8 {
    let every = every_of(std::env::var("LARP_CARD_TIMES").ok().as_deref());
    let k = os10_of(std::env::var("LARP_HNH_OS10").ok().as_deref());
    let s = match every {
        0 => OFF,
        1 => EVERY_FRAME,
        n => {
            // (OS-10: its frames, then at least one of rest.)
            OS10_K.store(k, Ordering::Release);
            EVERY.store(if k != 0 { n.max(MODES as u64 + 1) } else { n }, Ordering::Release);
            SAMPLE_REST
        }
    };
    match STATE.compare_exchange(UNREAD, s, Ordering::AcqRel, Ordering::Acquire) {
        Ok(_) => {
            if s == SAMPLE_REST {
                tracing::info!(
                    every,
                    "LARP_CARD_TIMES: the card's time is summed over one frame in {every} (HNH, sampled), nothing on the others"
                );
                if k != 0 {
                    tracing::info!(
                        k,
                        "LARP_HNH_OS10: each sample is {MODES} frames in a row, dense, sparse (a list's first and last \
                         timestamps), after ({k} full barriers behind each title barrier call that does not wait for \
                         all) and between (a full barrier at every {BETWEEN_EVERY}nd change of kind), at most \
                         {ADDED_MOST} added a frame, their order turning (HNH, OS-10)"
                    );
                }
            } else if k != 0 {
                tracing::warn!("LARP_HNH_OS10 is set without LARP_CARD_TIMES=echantillon:<N>: nothing done (HNH, OS-10)");
            }
            s
        }
        Err(now) => now,
    }
}

/// HNH (OS-10): the kind of a measured frame and of a list that took its
/// timestamps in one ([`OnList::mode`]): none (no OS-10, or a list not
/// measured), dense, sparse, after, between ([`mode_of`]).
const MODE_NONE: u8 = 0;
const MODE_DENSE: u8 = 1;
const MODE_SPARSE: u8 = 2;
const MODE_AFTER: u8 = 3;
const MODE_BETWEEN: u8 = 4;
/// The kinds of measured frame: the frames of one sample.
const MODES: usize = 4;
const MODE_NAMES: [&str; MODES] = ["dense", "sparse", "after", "between"];

/// HNH (OS-10): the full barriers recorded behind each title barrier call
/// in an after frame (0: OS-10 off).
static OS10_K: AtomicU64 = AtomicU64::new(0);
/// The most `LARP_HNH_OS10` may ask for.
const OS10_K_MOST: u64 = 8;
/// Between frames: a full barrier at every this many changes of kind.
const BETWEEN_EVERY: u32 = 2;
/// The most full barriers added in one after or between frame (the review
/// of 1609564: some 750 in a between frame, +5 to +40 ms, so 7 to 53 µs
/// each; 128 is +0.9 to +6.8 ms, +5 ms at most up to 39 µs each: an
/// estimate, which the after and between lines measure).
const ADDED_MOST: u64 = 128;
/// Per kind of measured frame, the full barriers asked for since its
/// sample began ([`os10_room`]).
static OS10_SPENT: [AtomicU64; MODES] = [const { AtomicU64::new(0) }; MODES];

/// HNH (OS-10): of `want` full barriers to add in the measured frame of kind
/// `mode` (after or between), those still under [`ADDED_MOST`] for it; the
/// others are not added.
fn os10_room(mode: u8, want: u64) -> u64 {
    let spent = OS10_SPENT[usize::from(mode - MODE_DENSE)].fetch_add(want, Ordering::Relaxed);
    want.min(ADDED_MOST.saturating_sub(spent))
}

/// HNH (OS-10): the kind of the frame being made, while it is measured.
static TREATMENT: AtomicU8 = AtomicU8::new(MODE_DENSE);

/// What `LARP_HNH_OS10` asks for: 0 nothing (unset, empty, 0, or not
/// Unicode); a number from 1 to [`OS10_K_MOST`] is the full barriers behind
/// each title barrier call in an after frame; any other value is 1.
fn os10_of(value: Option<&str>) -> u64 {
    let Some(value) = value.map(str::trim).filter(|v| !v.is_empty() && *v != "0") else {
        return 0;
    };
    match value.parse::<u64>() {
        Ok(k) if (1..=OS10_K_MOST).contains(&k) => k,
        _ => 1,
    }
}

/// The measured frames of one sample in a row: [`MODES`] with OS-10, else 1.
#[inline(always)]
fn on_frames() -> u64 {
    if OS10_K.load(Ordering::Relaxed) != 0 { MODES as u64 } else { 1 }
}

/// HNH (OS-10): the kind of the measured frame `window` ([`WINDOW`], from 1),
/// `on` of them a sample: each kind once a sample, its place turning by one
/// from a sample to the next, so that each kind stands as often at each
/// place (first after rest, or behind another; an odd frame or an even).
fn mode_of(window: u64, on: u64) -> u8 {
    if on <= 1 {
        return MODE_DENSE;
    }
    let w = window.saturating_sub(1);
    ((w % on + w / on) % on) as u8 + MODE_DENSE
}

/// What `LARP_CARD_TIMES` asks for: 0 nothing, 1 every frame, N > 1 one
/// frame in N. Unset, empty and `0` are nothing, and any other value is
/// every frame, as in VODKA, but one that begins with `echantillon` (any
/// case; then `:` or `=` and N): a number that cannot be read, or 0, is
/// [`EVERY_DEFAULT`], and 1 is every frame.
fn every_of(value: Option<&str>) -> u64 {
    let Some(value) = value.filter(|v| !v.is_empty() && *v != "0") else {
        return 0;
    };
    let lower = value.trim().to_ascii_lowercase();
    let Some(rest) = lower.strip_prefix("echantillon") else {
        return 1;
    };
    match rest.trim_start_matches([':', '=', ' ']).trim().parse::<u64>() {
        Ok(n) if (1..=EVERY_MOST).contains(&n) => n,
        _ => EVERY_DEFAULT,
    }
}

/// Whether the card's time is summed by what ran in the frame being made
/// (`LARP_CARD_TIMES` set and not 0; sampled: a measured frame; with
/// OS-10, its dense one).
#[inline(always)]
pub(crate) fn times() -> bool {
    match state() {
        EVERY_FRAME => true,
        SAMPLE_ON => TREATMENT.load(Ordering::Relaxed) == MODE_DENSE,
        _ => false,
    }
}

/// Whether lists taken into use now take timestamps ([`times`], and with
/// OS-10 any measured frame).
#[inline(always)]
fn measuring() -> bool {
    matches!(state(), EVERY_FRAME | SAMPLE_ON)
}

/// Whether the card's time is summed in this run at all, every frame or
/// sampled.
#[inline(always)]
pub(crate) fn summed() -> bool {
    state() >= EVERY_FRAME
}

/// Whether the sums are sampled (`echantillon:<N>`).
#[inline(always)]
pub(crate) fn sampling() -> bool {
    state() >= SAMPLE_REST
}

/// Whether sends to the queues are noted ([`sending`], [`behind`]): with
/// the sums on every frame, or in and right after a measured one.
#[inline(always)]
fn noted() -> bool {
    matches!(state(), EVERY_FRAME | SAMPLE_ON | SAMPLE_TAIL)
}

/// Whether lists take timestamps at all in this run.
#[inline(always)]
fn on() -> bool {
    larp_tracy::ON || summed()
}

/// Whether a draw is marked by its pipeline and not by its targets.
#[inline(always)]
pub(crate) fn draws_by_pipeline() -> bool {
    summed()
}

/// Marks a list keeps: one timestamp each and one at the close. By
/// pipeline a list marks far more often than for the profiler's zones.
/// (HNH, sampled: one fewer, so that a list's read-back buffer is 64 KiB
/// and not 16 bytes more, which a buffer of its own rounds up to 128 KiB,
/// [`read_back_bytes`].)
fn limit() -> usize {
    if !summed() {
        LIMIT_ZONES
    } else if sampling() {
        LIMIT_SAMPLED
    } else {
        LIMIT_SUMMED
    }
}

/// [`limit`]: for the profiler's zones only, with the sums on every frame,
/// and sampled.
const LIMIT_ZONES: usize = 255;
const LIMIT_SUMMED: usize = 4095;
const LIMIT_SAMPLED: usize = 4094;

/// Marks not taken since the last report because their list was full.
static FULL: AtomicU64 = AtomicU64::new(0);

/// Frames presented since the last report: what the sums are divided by.
/// (The frame line's own count is of its last second only, and the line
/// and the report come every five.) Sampled: the frames measured.
static FRAMES: AtomicU64 = AtomicU64::new(0);

/// Sampled: the presents counted, and those since the last report.
static PRESENTS: AtomicU64 = AtomicU64::new(0);
static PRESENTED: AtomicU64 = AtomicU64::new(0);

/// Sampled: the measured frames begun, the last one's number. A measured
/// list keeps it ([`Marks::window`]): the time between lists of two
/// samples is not counted.
static WINDOW: AtomicU64 = AtomicU64::new(0);

/// At each frame presented.
#[inline(always)]
pub(crate) fn frame() {
    match state() {
        EVERY_FRAME => {
            FRAMES.fetch_add(1, Ordering::Relaxed);
        }
        SAMPLE_REST | SAMPLE_ON | SAMPLE_TAIL => sample_frame(),
        _ => {}
    }
}

/// Sampled, at each frame presented (on the title's present, one thread):
/// the frame that ends counts if it was measured, and the one that begins
/// is measured, in the tail of one, or neither ([`sample_state`]).
#[inline(never)]
fn sample_frame() {
    let was = STATE.load(Ordering::Relaxed);
    if was == SAMPLE_ON {
        // (OS-10: the dense one, and each kind apart.)
        let mode = TREATMENT.load(Ordering::Relaxed);
        if mode == MODE_DENSE {
            FRAMES.fetch_add(1, Ordering::Relaxed);
        }
        if OS10_K.load(Ordering::Relaxed) != 0 {
            OS10_FRAMES[usize::from(mode - MODE_DENSE)].fetch_add(1, Ordering::Relaxed);
        }
    }
    PRESENTED.fetch_add(1, Ordering::Relaxed);
    let every = EVERY.load(Ordering::Acquire).max(2);
    let n = PRESENTS.fetch_add(1, Ordering::Relaxed) + 1;
    let next = sample_state(n, every, on_frames());
    if next == SAMPLE_ON {
        let window = WINDOW.fetch_add(1, Ordering::Relaxed) + 1;
        TREATMENT.store(mode_of(window, on_frames()), Ordering::Relaxed);
        if n % every == 0 {
            // (OS-10: a sample begins, each kind's frame its barriers anew.)
            for spent in &OS10_SPENT {
                spent.store(0, Ordering::Relaxed);
            }
        }
        // Waits put on the queues before it are not its submissions'.
        for waits in &WAITS {
            waits.store(0, Ordering::Relaxed);
        }
    }
    // The title's fence signals are followed no further than a measured
    // frame's tail: those still pending are dropped as one begins and once
    // its tail is over (`crate::framewaits::forget_pending`). (OS-10: as
    // the first of a sample's frames begins.)
    if (next == SAMPLE_ON && n % every == 0) || (next == SAMPLE_REST && was != SAMPLE_REST) {
        crate::framewaits::forget_pending();
    }
    STATE.store(next, Ordering::Release);
}

/// Sampled: what the hitch line of the frame that ends now adds (`crate::host`,
/// read before [`frame`] at the same present): ` card_sample=1` for the
/// measured frame and its tail (the [`TAIL`] frames after it), which its
/// timestamps, the sums of its lists where they land and the notes of
/// their sends may have lengthened, so that a reader can leave them out of
/// a game's 1 % low and hitches; else nothing.
pub(crate) fn hitch_mark() -> &'static str {
    if !sampling() {
        return "";
    }
    if near_sample(PRESENTS.load(Ordering::Relaxed), EVERY.load(Ordering::Relaxed)) { " card_sample=1" } else { "" }
}

/// [`hitch_mark`]: whether the frame that began at present `n` (counted)
/// is a measured one, one in `every`, or in its tail (none before the
/// first measured one).
fn near_sample(n: u64, every: u64) -> bool {
    sample_state(n, every.max(2), on_frames()) != SAMPLE_REST
}

/// Sampled, one frame in `every` (2 or more), `on` measured in a row: the
/// state of the frame that begins at present `n` (counted), as
/// [`phase_state_with`] but rest before the first measured frame (present
/// `every`). Measured before it, frames 1 to `on - 1` would not be marked
/// ([`hitch_mark`]) and, with OS-10, would put [`WINDOW`] out of step for
/// the whole game: each sample one kind short and one twice ([`mode_of`]).
fn sample_state(n: u64, every: u64, on: u64) -> u8 {
    if n < every { SAMPLE_REST } else { phase_state_with(n, every, on) }
}

/// Sampled, one frame in `every` (2 or more): the state of the frame that
/// begins at present `n`.
#[cfg(test)]
fn phase_state(n: u64, every: u64) -> u8 {
    phase_state_with(n, every, on_frames())
}

/// The phase of present `n` with `on` frames measured in a row (OS-10: [`MODES`]),
/// `every` more than `on`.
fn phase_state_with(n: u64, every: u64, on: u64) -> u8 {
    let phase = n % every;
    if phase < on {
        SAMPLE_ON
    } else if phase < on + TAIL.min(every.saturating_sub(on + 1)) {
        SAMPLE_TAIL
    } else {
        SAMPLE_REST
    }
}

thread_local! {
    /// What the title is recording on this thread ([`title_records`]).
    static SCOPE: Cell<Option<&'static str>> = const { Cell::new(None) };
}

/// Says what the title records on this thread from here on (`None`:
/// nothing named), and what was said before: the name of a zone around
/// the work recorded meanwhile. For a hook around a stretch of the
/// title's recording, which puts back what it got.
pub fn title_records(what: Option<&'static str>) -> Option<&'static str> {
    SCOPE.replace(what)
}

/// The timestamps of a list and where they are read.
struct Stamps {
    heap: ID3D12QueryHeap,
    /// Room for the heap's timestamps twice: a close reads them back into
    /// the first half, and a close that measures the read-back
    /// ([`PROBE_EVERY`]) into the second half first.
    back: ID3D12Resource,
    /// `back`, mapped for as long as it lives.
    at: *const u64,
    /// The heap's timestamps: the bytes of half of `back`, over 8.
    count: u32,
}

// SAFETY: the pointer is into a mapped buffer the struct owns.
unsafe impl Send for Stamps {}

/// The bytes of the read-back buffer of a heap of `count` timestamps
/// ([`Stamps::back`]): room for them twice.
fn read_back_bytes(count: u32) -> u64 {
    u64::from(count) * 8 * 2
}

/// HNH, sampled: the timestamps of title lists measured before and taken
/// into use again without any ([`OnList::reset`], [`marked`]), for the next
/// measured list. A list measured once does not keep its heap and read-back
/// for the whole game: about those of one measured frame's lists are alive.
static SPARE_STAMPS: Mutex<Vec<Stamps>> = Mutex::new(Vec::new());

/// [`SPARE_STAMPS`] kept at most; more are let go.
const SPARE_STAMPS_MOST: usize = 1024;

/// HNH, sampled: `m`'s timestamps to [`SPARE_STAMPS`], if they are a title
/// list's (a layer's few stay with it, [`layer`]). Their list was taken into
/// use again: what its last recording asked of them has run.
fn give_back(m: &mut Marks) {
    if !m.stamps.as_ref().is_some_and(|s| s.count as usize == limit() + 2) {
        return;
    }
    let mut spare = SPARE_STAMPS.lock().unwrap_or_else(|e| e.into_inner());
    if spare.len() < SPARE_STAMPS_MOST {
        spare.extend(m.stamps.take());
    } else {
        m.stamps = None;
    }
}

/// A place in a list where its work became another kind.
struct Mark {
    scope: Option<&'static str>,
    name: Cow<'static, str>,
    /// HNH: the title's phase whose commands these are ([`hnh_etapes`]).
    etape: u16,
}

#[derive(Default)]
struct Marks {
    stamps: Option<Stamps>,
    /// Mark `i` is at timestamp `i`.
    marks: Vec<Mark>,
    /// Whether this recording takes timestamps: a profiler was connected
    /// at its first mark.
    on: bool,
    /// Timestamps the close copied out (0: none): one for each mark and
    /// the close's.
    closed: usize,
    /// The close measured its read-back ([`PROBE_EVERY`]): one more
    /// timestamp is behind those, taken after a read-back.
    probed: bool,
    /// Sampled: the measured frame ([`WINDOW`]) this recording took its
    /// timestamps in.
    window: u64,
    /// HNH: what the card counts of the programs followed ([`hnh_points`]).
    points: hnh_points::DeLaListe,
}

// SAFETY: the pointer is into a mapped buffer the struct owns.
unsafe impl Send for Marks {}

/// Sampled, a list's key ([`OnList::key`]; a mark's is odd): taken into use
/// outside a measured frame, this recording takes no timestamps.
const SKIPPED: u64 = 2;
/// Sampled: as [`SKIPPED`], and work was recorded into it (a mark was
/// asked for): where it runs between measured lists, the time between
/// them is not known ([`CHAINS`]).
const SKIPPED_WORK: u64 = 4;

/// A host list's marks.
#[derive(Default)]
pub(crate) struct OnList {
    /// What the last mark was for (0: none since the reset; sampled, also
    /// [`SKIPPED`] or [`SKIPPED_WORK`]).
    key: AtomicU64,
    marks: Mutex<Marks>,
    /// HNH (OS-10): the kind of the measured frame this recording took its
    /// timestamps in (`MODE_`; none without OS-10 or timestamps), from its
    /// first mark; and in a between one its changes of kind since.
    mode: AtomicU8,
    seen: AtomicU32,
    /// HNH (OS-10): the full barriers added to this recording, which do not
    /// run if the list is folded ([`os10_folded`]).
    added: AtomicU32,
}

impl OnList {
    fn marks(&self) -> std::sync::MutexGuard<'_, Marks> {
        self.marks.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Sampled: whether this recording takes no timestamps.
    #[inline(always)]
    fn skipped(&self) -> bool {
        matches!(self.key.load(Ordering::Relaxed), SKIPPED | SKIPPED_WORK)
    }

    /// For a list taken into use again.
    pub(crate) fn reset(&self) {
        if !on() {
            return;
        }
        let mut skip = false;
        if sampling() {
            // Taken into use outside a measured frame: no timestamps until
            // the next reset. One that took none before has nothing to clear.
            skip = !(measuring() || larp_tracy::connected());
            if matches!(self.key.swap(if skip { SKIPPED } else { 0 }, Ordering::Relaxed), SKIPPED | SKIPPED_WORK) {
                return;
            }
        } else {
            self.key.store(0, Ordering::Relaxed);
        }
        let mut m = self.marks();
        m.marks.clear();
        hnh_points::vider(&mut m.points);
        (m.on, m.closed, m.probed) = (false, 0, false);
        self.mode.store(MODE_NONE, Ordering::Relaxed);
        self.added.store(0, Ordering::Relaxed);
        if skip {
            // (Its timestamps go back for the next measured list.)
            give_back(&mut m);
        }
    }
}

/// A heap of `count` timestamps for a list and its read-back buffer: one
/// for each mark the list may take, the close's, and the one a close that
/// measures its read-back takes.
fn stamps(count: u32) -> Option<Stamps> {
    let device = &crate::host::host()?.device;
    let mut heap: Option<ID3D12QueryHeap> = None;
    let mut back: Option<ID3D12Resource> = None;
    let readback = D3D12_HEAP_PROPERTIES { Type: D3D12_HEAP_TYPE_READBACK, ..Default::default() };
    let desc = D3D12_RESOURCE_DESC {
        Dimension: D3D12_RESOURCE_DIMENSION_BUFFER,
        Width: read_back_bytes(count),
        Height: 1,
        DepthOrArraySize: 1,
        MipLevels: 1,
        SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
        Layout: D3D12_TEXTURE_LAYOUT_ROW_MAJOR,
        ..Default::default()
    };
    let mut at = std::ptr::null_mut();
    // SAFETY: plain object creation; a read-back buffer may stay mapped.
    unsafe {
        device
            .CreateQueryHeap(
                &D3D12_QUERY_HEAP_DESC { Type: D3D12_QUERY_HEAP_TYPE_TIMESTAMP, Count: count, NodeMask: 0 },
                &mut heap,
            )
            .ok()?;
        device
            .CreateCommittedResource(&readback, D3D12_HEAP_FLAG_NONE, &desc, D3D12_RESOURCE_STATE_COPY_DEST, None, &mut back)
            .ok()?;
        back.as_ref()?.Map(0, None, Some(&mut at)).ok()?;
    }
    crate::hostmem::committed(crate::hostmem::Pool::Diagnostics, &readback, back.as_ref()?);
    Some(Stamps { heap: heap?, back: back?, at: at.cast(), count })
}

/// Before work of kind `what` (not 0) is recorded into `list`: a mark
/// named by `name` if the last one was for another kind or under another
/// phase of the title's.
#[inline(always)]
pub(crate) fn mark(list: &HostList, what: u64, name: impl FnOnce() -> Cow<'static, str>) {
    if !on() {
        return;
    }
    let last = list.zones.key.load(Ordering::Relaxed);
    // Sampled: a recording that takes no timestamps, now with work.
    if last == SKIPPED {
        list.zones.key.store(SKIPPED_WORK, Ordering::Relaxed);
        return;
    }
    if last == SKIPPED_WORK {
        return;
    }
    let scope = SCOPE.get();
    let key = (what ^ scope.map_or(0, |s| (s.as_ptr() as u64).rotate_left(32))) | 1;
    if last != key {
        // (OS-10: a list of a sparse, after or between frame takes no more.)
        if list.zones.mode.load(Ordering::Relaxed) >= MODE_SPARSE {
            os10_change(list, key);
        } else {
            list.flush_pending_barriers();
            marked(&list.list, &list.zones, key, scope, name());
        }
    }
}

/// HNH (OS-10): the work recorded into `list`, a list of a sparse, after or
/// between frame past its first timestamp, becomes another kind (`key`): no
/// timestamp; in a between frame, at every [`BETWEEN_EVERY`]-th change a
/// full barrier before it. A barrier only orders: what is drawn is the
/// same, later.
#[cold]
#[inline(never)]
fn os10_change(list: &HostList, key: u64) {
    list.zones.key.store(key, Ordering::Relaxed);
    if list.zones.mode.load(Ordering::Relaxed) == MODE_BETWEEN
        && list.zones.seen.fetch_add(1, Ordering::Relaxed) % BETWEEN_EVERY == BETWEEN_EVERY - 1
        && os10_room(MODE_BETWEEN, 1) == 1
    {
        // (0.7.6: the title's own may still be queued; they go first.)
        list.flush_pending_barriers();
        crate::barriers::sync_on(&list.list7);
        list.zones.added.fetch_add(1, Ordering::Relaxed);
        OS10_ADDED[usize::from(MODE_BETWEEN - MODE_DENSE)].fetch_add(1, Ordering::Relaxed);
    }
}

/// HNH (OS-10): the kind of the measured frame `list`'s recording takes its
/// timestamps in (`MODE_`, [`OnList::mode`]); none mostly. One relaxed load,
/// for each title barrier call (`crate::barriers`).
#[inline(always)]
pub(crate) fn os10_mode(list: &HostList) -> u8 {
    list.zones.mode.load(Ordering::Relaxed)
}

/// The scopes of a title barrier call ([`os10_barrier`]), as
/// `crate::barriers::os10_scope` reads them.
pub(crate) const SCOPES: usize = 6;
const SCOPE_NAMES: &str =
    "all, with the copy, compute to compute, other, nothing recorded, waits for earlier work";
/// Of [`SCOPES`]: a sync of all on either side.
const SCOPE_ALL: usize = 0;
/// Of [`SCOPES`]: the call recorded nothing.
pub(crate) const SCOPE_NOTHING: usize = 4;
/// The title's wait for earlier work (a full barrier).
pub(crate) const SCOPE_WAIT: usize = 5;

/// HNH (OS-10): a title barrier call of scope `scope` was recorded into
/// `list`, a list of a measured frame of kind `mode` (not none): counted,
/// and the full barriers to record behind it ([`os10_adds`]: in an after
/// frame `k`, fewer near [`ADDED_MOST`]).
#[cold]
#[inline(never)]
pub(crate) fn os10_barrier(list: &HostList, mode: u8, scope: usize) -> u64 {
    let at = usize::from(mode.saturating_sub(MODE_DENSE)).min(MODES - 1);
    OS10_CALLS[at][scope.min(SCOPES - 1)].fetch_add(1, Ordering::Relaxed);
    if !os10_adds(mode, scope) {
        return 0;
    }
    let k = os10_room(MODE_AFTER, OS10_K.load(Ordering::Relaxed));
    list.zones.added.fetch_add(k as u32, Ordering::Relaxed);
    OS10_ADDED[at].fetch_add(k, Ordering::Relaxed);
    k
}

/// HNH (OS-10): whether full barriers go behind a title call of scope
/// `scope` in a frame of kind `mode`: in an after frame, behind a call
/// that recorded some and does not already wait for all (a sync of all,
/// the title's wait), where one would cost next to nothing and lower the
/// price found for one (the review of 1609564).
fn os10_adds(mode: u8, scope: usize) -> bool {
    mode == MODE_AFTER && !matches!(scope, SCOPE_ALL | SCOPE_NOTHING | SCOPE_WAIT)
}

/// HNH (OS-10): `zones`' list is folded (title barriers alone, run again
/// in the prelude of a list sent after it, without the barriers added and
/// outside every measured list, `crate::host`): those added to it are not
/// placed, and come off the count. One relaxed load mostly.
#[inline(always)]
pub(crate) fn os10_folded(zones: &OnList) {
    let mode = zones.mode.load(Ordering::Relaxed);
    if mode >= MODE_AFTER {
        let added = zones.added.swap(0, Ordering::Relaxed);
        OS10_FOLDED[usize::from(mode - MODE_DENSE).min(MODES - 1)].fetch_add(u64::from(added), Ordering::Relaxed);
    }
}

/// HNH (OS-10), per kind of measured frame: the frames (counted at their
/// present); the title's barrier calls by scope; the full barriers added,
/// and of them those of a list folded ([`os10_folded`]).
static OS10_FRAMES: [AtomicU64; MODES] = [const { AtomicU64::new(0) }; MODES];
static OS10_CALLS: [[AtomicU64; SCOPES]; MODES] = [const { [const { AtomicU64::new(0) }; SCOPES] }; MODES];
static OS10_ADDED: [AtomicU64; MODES] = [const { AtomicU64::new(0) }; MODES];
static OS10_FOLDED: [AtomicU64; MODES] = [const { AtomicU64::new(0) }; MODES];
/// Per kind and host queue, the lists landed: the ticks from their first
/// timestamp to their last, their count, their stretches (timestamps less
/// one each).
static OS10_LISTS: [[[AtomicU64; 3]; 2]; MODES] =
    [const { [const { [const { AtomicU64::new(0) }; 3] }; 2] }; MODES];

/// [`mark`] for work of the layer's own, by its name.
#[inline(always)]
pub(crate) fn own(list: &HostList, name: &'static str) {
    mark(list, name.as_ptr() as u64, || Cow::Borrowed(name));
}

/// A mark of `zones`, the marks of `list`, open.
fn marked(
    list: &ID3D12GraphicsCommandList,
    zones: &OnList,
    key: u64,
    scope: Option<&'static str>,
    name: Cow<'static, str>,
) {
    zones.key.store(key, Ordering::Relaxed);
    let mut m = zones.marks();
    if m.marks.is_empty() {
        m.on = measuring() || larp_tracy::connected();
        if m.on && m.stamps.is_none() {
            // (HNH, sampled: those another list gave back first.)
            let spare = if sampling() { SPARE_STAMPS.lock().unwrap_or_else(|e| e.into_inner()).pop() } else { None };
            m.stamps = spare.or_else(|| stamps(limit() as u32 + 2));
            m.on = m.stamps.is_some();
        }
        if m.on {
            m.window = WINDOW.load(Ordering::Relaxed);
            // (OS-10: the kind of its measured frame, by its number.)
            if sampling() && OS10_K.load(Ordering::Relaxed) != 0 && state() == SAMPLE_ON {
                zones.mode.store(mode_of(m.window, MODES as u64), Ordering::Relaxed);
                zones.seen.store(0, Ordering::Relaxed);
                zones.added.store(0, Ordering::Relaxed);
            }
        } else if sampling() {
            // Sampled: none until the next reset (its first mark came after
            // the measured frame, or its timestamps could not be made); the
            // ones it has go back for another list.
            zones.key.store(SKIPPED_WORK, Ordering::Relaxed);
            give_back(&mut m);
        }
    }
    if !m.on {
        return;
    }
    hnh_points::finir(list, &mut m.points);
    if m.marks.len() == limit() {
        FULL.fetch_add(1, Ordering::Relaxed);
        return;
    }
    let at = m.marks.len() as u32;
    if let Some(stamps) = &m.stamps {
        // SAFETY: an open list and its own heap.
        unsafe { list.EndQuery(&stamps.heap, D3D12_QUERY_TYPE_TIMESTAMP, at) };
    }
    hnh_points::marque(list, &mut m.points, at as usize, &name);
    m.marks.push(Mark { scope, name, etape: hnh_etapes::de_la_marque() });
}

/// At the close of `list`, behind everything recorded into it: the last
/// timestamp, and all of them into the list's buffer.
pub(crate) fn close(list: &HostList) {
    if !on() || (sampling() && list.zones.skipped()) {
        return;
    }
    close_on(&list.list, &list.zones);
}

/// [`close`] of `list`, whose marks are `zones`.
fn close_on(list: &ID3D12GraphicsCommandList, zones: &OnList) {
    let mut m = zones.marks();
    let count = m.marks.len() as u32;
    if !m.on || count == 0 {
        return;
    }
    hnh_points::fermer(list, &mut m.points);
    let Some(stamps) = &m.stamps else {
        return;
    };
    // One close in so many measures what the read-back takes: the same
    // read-back first, into the buffer's second half, and a timestamp
    // behind it. The read-back that counts then takes that timestamp too.
    // (Sampled: a measured list may close after its frame.)
    let probed = summed() && PROBES.fetch_add(1, Ordering::Relaxed) % PROBE_EVERY == 0;
    // SAFETY: an open list, its own heap and read-back buffer.
    unsafe {
        list.EndQuery(&stamps.heap, D3D12_QUERY_TYPE_TIMESTAMP, count);
        if probed {
            let half = u64::from(stamps.count) * 8;
            list.ResolveQueryData(&stamps.heap, D3D12_QUERY_TYPE_TIMESTAMP, 0, count + 1, &stamps.back, half);
            list.EndQuery(&stamps.heap, D3D12_QUERY_TYPE_TIMESTAMP, count + 1);
        }
        list.ResolveQueryData(&stamps.heap, D3D12_QUERY_TYPE_TIMESTAMP, 0, count + 1 + u32::from(probed), &stamps.back, 0);
    }
    (m.closed, m.probed) = (count as usize + 1, probed);
}

/// A list's read-back of its timestamps is on the card behind its last
/// timestamp, in the time before the next list ([`between`]). One close in
/// this many measures it, on lists as they come.
const PROBE_EVERY: u64 = 8;

/// The closes since the start, for [`PROBE_EVERY`].
static PROBES: AtomicU64 = AtomicU64::new(0);

/// What the measured read-backs took since the last report, per host queue.
static READ_BACKS: [Mutex<Sum>; 2] = [const { Mutex::new(Sum { stretches: 0, ticks: 0, longest: 0 }) }; 2];

/// A list of the layer's own ([`layer`]), one recording of it: its one
/// mark, the host queue that runs it, and where among its submission's
/// lists it runs.
pub(crate) struct Layer {
    /// The list, for [`layer_close`] to find it by.
    list: usize,
    zones: OnList,
    queue: usize,
    /// Sent to the graphics queue at once, ahead of its submission's
    /// lists; else among them, on the submission's queue.
    ahead: bool,
    /// Coalesced onto the front of the submission's `ExecuteCommandLists`
    /// batch (before title list 0's own sync/prelude lists).
    prepended: bool,
    /// Among them: before the submission's title list of this place in
    /// the order they run (their number: behind all of them). Set by
    /// [`layers_before`].
    at: Option<usize>,
    /// Sent ahead: how it was sent, a submission of its own. Among the
    /// submission's lists, it is sent as they are.
    sent: Sending,
}

thread_local! {
    /// The layer's own lists recorded on this thread for the submission
    /// it prepares, in the order they were closed ([`layers_sent`] takes
    /// them).
    static LAYERS: RefCell<Vec<Layer>> = const { RefCell::new(Vec::new()) };
}

/// Layers whose runs were read, or will not be: their timestamps are
/// used again by the next [`layer`].
static SPARE: Mutex<Vec<Layer>> = Mutex::new(Vec::new());

/// At the start of `list`, a list of the layer's own, open and recorded
/// while a submission is prepared on this thread (or, the present's copy,
/// right before it): its first timestamp, under `name`. `ahead`: the list
/// goes to the graphics queue at once, ahead of the submission's lists;
/// else it runs among them. [`layer_close`] takes its last.
pub(crate) fn layer(list: &ID3D12GraphicsCommandList, ahead: bool, name: &'static str) {
    // (Sampled: in the tail of a measured frame too, without timestamps,
    // for the time between lists, [`landed_on`].)
    if !on() || !(noted() || larp_tracy::connected()) {
        return;
    }
    let spare = SPARE.lock().unwrap_or_else(|e| e.into_inner()).pop();
    let mut layer = match spare {
        Some(layer) => layer,
        None => {
            // One mark, the close's, and a measured read-back's.
            let Some(stamps) = stamps(3) else {
                return;
            };
            let zones = OnList::default();
            zones.marks().stamps = Some(stamps);
            Layer { list: 0, zones, queue: 0, ahead: false, prepended: false, at: None, sent: Sending::default() }
        }
    };
    layer.zones.reset();
    (layer.list, layer.queue, layer.ahead, layer.prepended, layer.at) =
        (list.as_raw() as usize, crate::queues::GRAPHICS, ahead, false, None);
    layer.sent = Sending::default();
    marked(list, &layer.zones, name.as_ptr() as u64 | 1, None, Cow::Borrowed(name));
    LAYERS.with(|l| l.borrow_mut().push(layer));
}

/// Before `list`, a list of the layer's own that [`layer`] began, is
/// closed: [`close`] for it.
pub(crate) fn layer_close(list: &ID3D12GraphicsCommandList) {
    if !on() {
        return;
    }
    let at = list.as_raw() as usize;
    LAYERS.with(|layers| {
        if let Some(layer) = layers.borrow_mut().iter_mut().rev().find(|x| x.list == at && x.zones.marks().closed == 0) {
            close_on(list, &layer.zones);
            // (A send ahead goes to its queue right after its close.)
            if layer.ahead
                && noted()
                && let Some(host) = crate::host::host()
            {
                layer.sent = Sending::now(host, crate::queues::GRAPHICS);
            }
        }
    });
}

/// A wait a host queue was told to make before it runs what is sent to it
/// from then on ([`behind`]): for the copy queue's fence.
pub(crate) const WAIT_COPY: u8 = 1;
/// For the other host queue's fence.
pub(crate) const WAIT_OTHER: u8 = 2;
/// The compute queue's, for the relay's fetch of card copies.
pub(crate) const WAIT_FETCH: u8 = 4;

/// The waits (`WAIT_`) put on each host queue since a submission's first
/// lists were last sent to it.
static WAITS: [AtomicU8; 2] = [const { AtomicU8::new(0) }; 2];

/// Host queue `queue` was told to make the wait `what` (a `WAIT_`): the
/// next submission sent to it stands behind it. With the sums on only.
pub(crate) fn behind(queue: usize, what: u8) {
    if noted() {
        WAITS[queue].fetch_or(what, Ordering::Relaxed);
    }
}

/// What a submission stood behind, for the report: the waits `behind`
/// (`WAIT_` bits) put on its queue ahead of it.
fn behind_name(behind: u8) -> &'static str {
    match behind {
        0 => "no wait put on the queue",
        WAIT_COPY => "behind a wait for the copy queue",
        WAIT_OTHER => "behind a wait for the other queue",
        WAIT_FETCH => "behind a wait for the relay's fetch",
        _ => "behind waits of several kinds",
    }
}

/// How lists came to their queue: the submission they were sent as, by a
/// number of its own (0: none taken); what the queue's clock read before
/// the call that sent its first lists (0: not read); and the waits put on
/// the queue ahead of them (`WAIT_` bits).
#[derive(Clone, Copy, Default)]
pub(crate) struct Sending {
    submission: u64,
    clock: u64,
    behind: u8,
    extrapolated: bool,
}

impl Sending {
    /// A submission about to go to host queue `queue`.
    fn now(host: &crate::host::Host, queue: usize) -> Self {
        static SUBMISSIONS: AtomicU64 = AtomicU64::new(0);
        let extrapolated = state() == SAMPLE_TAIL;
        Sending {
            extrapolated,
            submission: SUBMISSIONS.fetch_add(1, Ordering::Relaxed) + 1,
            // (HNH, sampled: in a measured frame's tail, [`tail_clock`].)
            clock: if extrapolated {
                tail_clock(host, queue)
            } else {
                host.queue_clock(queue).map_or(0, |(now, _)| now)
            },
            behind: WAITS[queue].swap(0, Ordering::Relaxed),
        }
    }
}

/// HNH, sampled: host queue `queue`'s clock at a send in a measured frame's
/// tail, without asking the card at every send ([`Sending::now`]): one
/// reading of it per tail and queue, with our clock read around it, then
/// that reading moved on by what our clock says went by since. Over a tail
/// (a few frames) the two clocks drift apart by a few microseconds at most
/// (estimation). 0: not read.
fn tail_clock(host: &crate::host::Host, queue: usize) -> u64 {
    struct Reading {
        window: u64,
        card: u64,
        hz: u64,
        at: std::time::Instant,
    }
    static READINGS: [Mutex<Option<Reading>>; 2] = [const { Mutex::new(None) }; 2];
    let window = WINDOW.load(Ordering::Relaxed);
    let mut reading = READINGS[queue].lock().unwrap_or_else(|e| e.into_inner());
    if let Some(r) = reading.as_ref().filter(|r| r.window == window) {
        return clock_after(r.card, r.hz, r.at.elapsed());
    }
    let before = std::time::Instant::now();
    let Some((card, hz)) = host.queue_clock(queue) else {
        return 0;
    };
    let at = before + before.elapsed() / 2;
    *reading = Some(Reading { window, card, hz, at });
    clock_after(card, hz, at.elapsed())
}

/// A card clock of `hz` ticks a second that read `card`, `since` later.
fn clock_after(card: u64, hz: u64, since: std::time::Duration) -> u64 {
    card.saturating_add((since.as_nanos() * u128::from(hz) / 1_000_000_000) as u64)
}

thread_local! {
    /// How the submission this thread prepares was sent, from its first
    /// lists' send on.
    static SENT: Cell<Sending> = const { Cell::new(Sending { submission: 0, clock: 0, behind: 0, extrapolated: false }) };
}

/// Before lists of the submission this thread prepares go to host queue
/// `queue`: noted at the first of them, for the time between lists
/// ([`between`]). With the sums on only.
pub(crate) fn sending(host: &crate::host::Host, queue: usize) {
    if !noted() {
        return;
    }
    if SENT.get().submission == 0 {
        SENT.set(Sending::now(host, queue));
    } else {
        // A wait put between a submission's sends holds lists inside it,
        // not the next submission.
        WAITS[queue].store(0, Ordering::Relaxed);
    }
}

/// What [`sending`] noted for the submission this thread prepared, for its
/// flight, which lands its lists with it ([`landed`]).
pub(crate) fn sent_at() -> Sending {
    SENT.take()
}

/// In a submission's preparing on host queue `queue`, once the lists of
/// the layer's own that run before its title list of place `run` (in the
/// order they run) are recorded: those not placed yet are placed there.
pub(crate) fn layers_before(run: usize, queue: usize) {
    if !on() {
        return;
    }
    LAYERS.with(|layers| {
        for layer in layers.borrow_mut().iter_mut().filter(|x| !x.ahead && x.at.is_none()) {
            (layer.at, layer.queue) = (Some(run), queue);
        }
    });
}

/// Places `list` (recorded with `ahead = false`) onto the front of the
/// submission's batch, ahead of title list 0 and its sync/prelude lists.
pub(crate) fn layer_prepend(list: &ID3D12GraphicsCommandList, queue: usize) {
    if !on() {
        return;
    }
    let at = list.as_raw() as usize;
    LAYERS.with(|layers| {
        if let Some(layer) = layers.borrow_mut().iter_mut().rev().find(|x| x.list == at && !x.ahead) {
            (layer.at, layer.queue, layer.prepended) = (Some(0), queue, true);
        }
    });
}

/// Upgrades any currently prepended layers to an immediate ahead-of-submission
/// batch (used when coalesced sends must flush ahead of `card_before`).
pub(crate) fn layers_flush_prepended(host: &crate::host::Host, queue: usize) {
    if !on() {
        return;
    }
    let sent = if noted() { Sending::now(host, queue) } else { Sending::default() };
    LAYERS.with(|layers| {
        for layer in layers.borrow_mut().iter_mut().filter(|x| x.prepended) {
            (layer.ahead, layer.prepended, layer.at, layer.queue, layer.sent) = (true, false, None, queue, sent);
        }
    });
}

/// At the end of a submission's preparing on host queue `queue`, with
/// `runs` title lists: the lists of the layer's own it recorded, those not
/// placed yet behind every title list, in the order the queues run them
/// (the sends ahead first). For its flight, which lands them
/// ([`layers_landed`]).
pub(crate) fn layers_sent(runs: usize, queue: usize) -> Vec<Layer> {
    if !on() {
        return Vec::new();
    }
    layers_before(runs, queue);
    let mut layers = LAYERS.with(|l| std::mem::take(&mut *l.borrow_mut()));
    layers.sort_by_key(|l| (l.at.unwrap_or(0), if l.ahead { 0u8 } else if l.prepended { 1 } else { 2 }));
    layers
}

/// At the end of a submission waited for at once, once it has run: the
/// lists of the layer's own it recorded are not read, as its title lists
/// are not.
pub(crate) fn layers_unread() {
    if !on() {
        return;
    }
    SENT.take();
    let layers = LAYERS.with(|l| std::mem::take(&mut *l.borrow_mut()));
    SPARE.lock().unwrap_or_else(|e| e.into_inner()).extend(layers);
}

/// As a flight lands, before its title list of place `run` in the order
/// they ran (`usize::MAX`: behind the last): its lists of the layer's own
/// that ran before it ([`layers_sent`]), each as [`landed`] lands a list.
/// `sent`: the flight's [`sent_at`].
pub(crate) fn layers_landed(layers: &mut Vec<Layer>, run: usize, sent: Sending) {
    if layers.is_empty() {
        return;
    }
    let n = layers.iter().take_while(|l| l.at.unwrap_or(0) <= run).count();
    let done: Vec<Layer> = layers.drain(..n).collect();
    for layer in &done {
        landed_on(layer.queue, &layer.zones, if layer.ahead { layer.sent } else { sent });
    }
    SPARE.lock().unwrap_or_else(|e| e.into_inner()).extend(done);
}

/// A host queue's row in the profiler, and when the profiler was last told
/// what the queue's clock reads.
struct Row {
    row: larp_tracy::CardRow,
    synced: Mutex<std::time::Instant>,
}

/// Host queue `queue`'s row, made at its first use; the profiler is told
/// the clock's reading again every second.
fn row(queue: usize) -> Option<&'static larp_tracy::CardRow> {
    static ROWS: [OnceLock<Option<Row>>; 2] = [const { OnceLock::new() }; 2];
    let host = crate::host::host()?;
    let row = ROWS[queue]
        .get_or_init(|| {
            let made = host.queue_clock(queue).and_then(|(now, hz)| {
                let name = ["card: graphics queue", "card: compute queue"][queue];
                larp_tracy::CardRow::new(name, now as i64, (1e9 / hz.max(1) as f64) as f32)
            });
            if made.is_none() {
                tracing::warn!(queue, "card time zones: none for this queue; its clock could not be read against ours");
            }
            made.map(|row| Row { row, synced: Mutex::new(std::time::Instant::now()) })
        })
        .as_ref()?;
    let mut synced = row.synced.lock().unwrap_or_else(|e| e.into_inner());
    if synced.elapsed().as_secs() >= 1
        && let Some((now, _)) = host.queue_clock(queue)
    {
        row.row.sync(now as i64);
        *synced = std::time::Instant::now();
    }
    Some(&row.row)
}

/// After the card ran `list` on host queue `queue`, lists in the order it
/// ran them: the list's zones, to the profiler. `sent`: how the list's
/// submission was sent ([`sent_at`]).
pub(crate) fn landed(queue: usize, list: &HostList, sent: Sending) {
    if !on() {
        return;
    }
    landed_on(queue, &list.zones, sent);
}

/// Sampled, per host queue: the lists with work and no timestamps that ran
/// on it ([`SKIPPED_WORK`]). Two measured lists with another count between
/// them did not run one after the other: the time between them is not
/// counted ([`between`]).
static CHAINS: [AtomicU64; 2] = [const { AtomicU64::new(0) }; 2];

/// [`landed`] for a list whose marks are `zones`.
fn landed_on(queue: usize, zones: &OnList, sent: Sending) {
    if sampling() {
        match zones.key.load(Ordering::Relaxed) {
            SKIPPED_WORK => {
                CHAINS[queue].fetch_add(1, Ordering::Relaxed);
                return;
            }
            SKIPPED => return,
            _ => {}
        }
    }
    let m = zones.marks();
    let Some(stamps) = m.stamps.as_ref().filter(|_| m.closed == m.marks.len() + 1) else {
        return;
    };
    // SAFETY: the mapped buffer the list's run copied `closed` timestamps
    // into; the run is over.
    let t = unsafe { std::slice::from_raw_parts(stamps.at, m.closed + usize::from(m.probed)) };
    // HNH (OS-10): its time by the kind of its frame; one not dense is not
    // summed by kind, nor between lists, as a list without timestamps.
    let mode = zones.mode.load(Ordering::Relaxed);
    if mode != MODE_NONE {
        let at = &OS10_LISTS[usize::from(mode - MODE_DENSE).min(MODES - 1)][queue];
        at[0].fetch_add(t[m.closed - 1].saturating_sub(t[0]), Ordering::Relaxed);
        at[1].fetch_add(1, Ordering::Relaxed);
        at[2].fetch_add(m.closed as u64 - 1, Ordering::Relaxed);
        if mode != MODE_DENSE {
            CHAINS[queue].fetch_add(1, Ordering::Relaxed);
            return;
        }
    }
    // (Sampled: a measured list lands after its frame.)
    if summed() {
        sum(queue, &m.marks, t);
        hnh_points::lire(queue, m.window, &m.points, &m.marks, t);
        hnh_etapes::ajouter(queue, m.marks.iter().map(|m| (m.etape, m.name.as_ref())), &t[..m.closed]);
        hnh_fonctions::ajouter(queue, m.marks.iter().map(|m| m.name.as_ref()), &t[..m.closed]);
        if sampling() {
            hnh_frise::liste(queue, m.window, sent.submission, m.marks.iter().map(|m| (m.etape, m.name.as_ref())), &t[..m.closed]);
        }
        // The list's end: its close, or behind the read-back a close that
        // measured it took first, so that the time to the next list holds
        // one read-back as any list's does.
        let mut end = t[m.closed - 1];
        if m.probed {
            READ_BACKS[queue].lock().unwrap_or_else(|e| e.into_inner()).add(t[m.closed].saturating_sub(end));
            end = end.max(t[m.closed]);
        }
        SPANS[queue].lock().unwrap_or_else(|e| e.into_inner()).spans.push(Span {
            start: t[0],
            end,
            sent,
            last: m.marks[m.marks.len() - 1].name.clone(),
            chain: (m.window, CHAINS[queue].load(Ordering::Relaxed)),
        });
    }
    if !larp_tracy::ON || !larp_tracy::connected() {
        return;
    }
    let Some(row) = row(queue) else {
        return;
    };
    let same = |a: Option<&str>, b: Option<&str>| a.map(str::as_ptr) == b.map(str::as_ptr);
    let mut i = 0;
    while i < m.marks.len() {
        let scope = m.marks[i].scope;
        let end = (i + 1..m.marks.len()).find(|&j| !same(m.marks[j].scope, scope)).unwrap_or(m.marks.len());
        if let Some(scope) = scope {
            row.begin(scope, t[i] as i64);
        }
        for k in i..end {
            row.begin(&m.marks[k].name, t[k] as i64);
            row.end(t[k + 1] as i64);
        }
        if scope.is_some() {
            row.end(t[end] as i64);
        }
        i = end;
    }
}

/// What the card's time by what ran holds of one kind of work on one queue
/// since the last report: its stretches, their ticks, the longest one's.
#[derive(Default, Clone, Copy)]
struct Sum {
    stretches: u64,
    ticks: u64,
    longest: u64,
}

/// [`Sum`]s by mark name, per host queue.
static SUMS: [Mutex<Option<std::collections::HashMap<String, Sum>>>; 2] = [const { Mutex::new(None) }; 2];

/// Adds a landed list's stretches to the sums of `queue`.
fn sum(queue: usize, marks: &[Mark], t: &[u64]) {
    let mut sums = SUMS[queue].lock().unwrap_or_else(|e| e.into_inner());
    let sums = sums.get_or_insert_with(Default::default);
    for (k, mark) in marks.iter().enumerate() {
        let ticks = t[k + 1].saturating_sub(t[k]);
        let s = match sums.get_mut(mark.name.as_ref()) {
            Some(s) => s,
            None => sums.entry(mark.name.as_ref().to_owned()).or_default(),
        };
        s.stretches += 1;
        s.ticks += ticks;
        s.longest = s.longest.max(ticks);
    }
}

/// The name of the time on a queue between its lists ([`between`]).
const BETWEEN: &str = "between lists";

/// A list landed on a host queue: its first and last timestamp, how it was
/// sent, the name of its last mark, and (sampled) its measured frame and
/// the count of its queue's [`CHAINS`] when it landed ((0, 0) with the
/// sums on every frame).
struct Span {
    start: u64,
    end: u64,
    sent: Sending,
    last: Cow<'static, str>,
    chain: (u64, u64),
}

/// A host queue's lists landed since the last report, and of those before
/// the one that reached furthest: its last timestamp, its last mark, its
/// submission and its `chain`.
struct Spans {
    spans: Vec<Span>,
    reach: u64,
    last: Cow<'static, str>,
    submission: u64,
    chain: (u64, u64),
}

/// [`Spans`] per host queue.
static SPANS: [Mutex<Spans>; 2] = [const {
    Mutex::new(Spans { spans: Vec::new(), reach: 0, last: Cow::Borrowed(""), submission: 0, chain: (0, 0) })
}; 2];

/// The time on a host queue that no landed list's timestamps cover
/// ([`between`]).
#[derive(Default)]
struct Gaps {
    all: Sum,
    /// Between two lists of one submission.
    inside: Sum,
    /// Before a submission's first list, until the submission was sent:
    /// the queue had nothing to run.
    unsent: Sum,
    /// Before a submission's first list, from when it was sent; and by the
    /// waits put on the queue ahead of the submission (`WAIT_` bits).
    sent: Sum,
    sent_behind: [Sum; 8],
    /// Of `sent_behind`, the stretches before a submission sent less than
    /// [`SENT_LATE_MS`] before the list ahead of it ended, or after: what
    /// the queue was told to wait for may still have been running.
    sent_late: [Sum; 8],
    /// By the same waits: how long a submission had been sent when the
    /// list ahead of it ended, of those sent before that.
    sent_lead: [Sum; 8],
    /// Before a submission's first list, when it was sent not read.
    unknown: Sum,
    /// `inside` and `sent`, by the last kind of work before the stretch.
    after: std::collections::HashMap<String, Sum>,
    /// Sampled: two measured lists of one sample, one after the other on
    /// the queue, with a list between them that took no timestamps
    /// ([`CHAINS`]): the time between them is not counted.
    lost: u64,
}

impl Sum {
    fn add(&mut self, ticks: u64) {
        if ticks > 0 {
            self.stretches += 1;
            self.ticks += ticks;
            self.longest = self.longest.max(ticks);
        }
    }
}

/// A submission sent less than this before the list ahead of it ended is
/// counted apart ([`Gaps`]): the copies and the other queue's work it was
/// put behind are sent just ahead of it, and take about this long or less.
const SENT_LATE_MS: u64 = 1;

/// The time on host queue `queue` since the last report that no landed
/// list's timestamps cover: each stretch from the end of one list to the
/// start of the next, in the order of their timestamps, by how the next
/// came to the queue ([`Gaps`]). The clock at a send is read on the
/// sending thread before the call that sends, so what the host's own
/// queueing of the call takes counts as time the queue had the list.
/// `late`: [`SENT_LATE_MS`] in the queue's ticks.
fn between(queue: usize, late: u64, hz: u64) -> Gaps {
    let mut observation = c21_submit::enabled().then(|| c21_submit::Meter::new(queue, hz));
    let mut spans = SPANS[queue].lock().unwrap_or_else(|e| e.into_inner());
    let landed = std::mem::take(&mut spans.spans);
    let gaps = gaps_of_observed(&mut spans, landed, late, observation.as_mut());
    drop(spans);
    if let Some(meter) = observation { meter.report(gaps.lost); }
    gaps
}

/// [`between`] of the lists `landed`, after those `spans` reached. Sampled,
/// only between two lists of one `chain`; with the sums on every frame all
/// chains are one.
#[cfg(test)]
fn gaps_of(spans: &mut Spans, landed: Vec<Span>, late: u64) -> Gaps {
    gaps_of_observed(spans, landed, late, None)
}
fn gaps_of_observed(spans: &mut Spans, mut landed: Vec<Span>, late: u64,
                    mut observation: Option<&mut c21_submit::Meter>) -> Gaps {
    landed.sort_unstable_by_key(|s| s.start);
    let mut gaps = Gaps::default();
    for s in landed {
        if spans.reach != 0 && s.chain != spans.chain {
            if s.chain.0 == spans.chain.0 {
                gaps.lost += 1;
            }
        } else if spans.reach != 0 && s.start > spans.reach {
            let gap = s.start - spans.reach;
            gaps.all.add(gap);
            let had = if s.sent.submission != 0 && s.sent.submission == spans.submission {
                gaps.inside.add(gap);
                gap
            } else if s.sent.clock == 0 {
                gaps.unknown.add(gap);
                0
            } else {
                let cut = s.sent.clock.clamp(spans.reach, s.start);
                gaps.unsent.add(cut - spans.reach);
                if let Some(meter) = observation.as_deref_mut() {
                    meter.observe(spans.submission, s.sent.submission, s.chain.0, s.sent.behind,
                                  s.sent.extrapolated, spans.reach, s.sent.clock, s.start, s.end);
                }
                gaps.sent.add(s.start - cut);
                let behind = usize::from(s.sent.behind & 7);
                gaps.sent_behind[behind].add(s.start - cut);
                let lead = spans.reach.saturating_sub(s.sent.clock);
                gaps.sent_lead[behind].add(lead);
                if lead < late {
                    gaps.sent_late[behind].add(s.start - cut);
                }
                s.start - cut
            };
            if had > 0 {
                match gaps.after.get_mut(spans.last.as_ref()) {
                    Some(sum) => sum.add(had),
                    None => gaps.after.entry(spans.last.as_ref().to_owned()).or_default().add(had),
                }
            }
        }
        if s.end >= spans.reach || s.chain != spans.chain {
            (spans.reach, spans.last, spans.submission, spans.chain) = (s.end, s.last, s.sent.submission, s.chain);
        }
    }
    gaps
}

/// With `LARP_CARD_TIMES`, behind the frame line: the card's time since
/// the last report by what ran, over the frames presented since. Per queue the sum of all
/// stretches a frame and the marks full lists did not take; then the
/// heaviest forty kinds of both queues with their milliseconds a frame,
/// stretches a frame and longest stretch, the time between lists
/// ([`between`]) among them but not in the queue's sum (all of it, its
/// parts, what the lists' read-backs took by those measured, and on the
/// graphics queue the three heaviest kinds of work that the time a list
/// was the queue's and not begun followed); then the draws
/// summed over all pipelines by the program of their last stage, the
/// heaviest thirty.
pub(crate) fn report() {
    let state = state();
    if state < EVERY_FRAME {
        return;
    }
    // Sampled: a report waits for a measured frame, and for its lists to
    // land (its tail); what it sums meanwhile goes to the next. (OS-10: for
    // all of a sample's frames, the rest after them.)
    let os10 = state >= SAMPLE_REST && OS10_K.load(Ordering::Relaxed) != 0;
    let busy = if os10 { state != SAMPLE_REST } else { state == SAMPLE_TAIL };
    if state >= SAMPLE_REST && (busy || FRAMES.load(Ordering::Relaxed) == 0) {
        return;
    }
    let frames = FRAMES.swap(0, Ordering::Relaxed).max(1) as f64;
    let mut c23 = c23_familles::Report::begin(frames as u64, state >= SAMPLE_REST && !os10);
    let mut all: Vec<(f64, f64, f64, String)> = Vec::new();
    let mut queues = [(0.0, 0); 2];
    let mut lost = [0u64; 2];
    // OS-10: the dense frames' kinds by genre ([`genre`]), ms and stretches
    // a frame, per queue; the queues' clocks.
    let mut genres = [[(0.0f64, 0.0f64); GENRES]; 2];
    let mut clocks = [0u64; 2];
    // The draws again by the program of their last stage: one pixel
    // program is in many pipelines, each too light for the forty.
    let mut last_stage: std::collections::HashMap<String, f64> = Default::default();
    // Per queue, by the waits put on it: how its submissions stood.
    let mut stood: Vec<String> = Vec::new();
    for queue in 0..2 {
        let hz = crate::host::host().and_then(|h| h.queue_clock(queue)).map(|(_, hz)| hz).filter(|&hz| hz != 0);
        let gaps = between(queue, hz.map_or(0, |hz| hz * SENT_LATE_MS / 1000), hz.unwrap_or(0));
        lost[queue] = gaps.lost;
        clocks[queue] = hz.unwrap_or(0);
        let sums = SUMS[queue].lock().unwrap_or_else(|e| e.into_inner()).take();
        if let Some(p) = &mut c23 { p.source(queue, hz, sums.as_ref(), &gaps); }
        let Some(sums) = sums else {
            continue;
        };
        let Some(hz) = hz else {
            continue;
        };
        let ms = |ticks: u64| ticks as f64 * 1e3 / hz as f64;
        queues[queue] = (sums.values().map(|s| ms(s.ticks)).sum::<f64>() / frames, sums.len());
        if os10 {
            for (name, s) in &sums {
                let g = &mut genres[queue][genre(name)];
                (g.0, g.1) = (g.0 + ms(s.ticks) / frames, g.1 + s.stretches as f64 / frames);
            }
        }
        let tag = ["", " (compute queue)"][queue];
        for (name, s) in &sums {
            #[cfg(feature = "replay")]
            if matches!(name.as_str(), "aa-A" | "aa-B" | "ab-A" | "ab-B") {
                tracing::info!(arm = name.as_str(), queue, hz, ticks = s.ticks, samples = s.stretches, "live RCAS dispatch timing");
            }
            if let Some(programs) = name.strip_prefix(DRAWS) {
                let last = programs.rsplit(" + ").next().unwrap_or(programs);
                *last_stage.entry(last.to_owned()).or_default() += ms(s.ticks) / frames;
            }
        }
        all.extend(
            sums.into_iter()
                .map(|(name, s)| {
                    let cost = ms(s.ticks) / frames;
                    if let Some(p) = &mut c23 { p.observe(queue, &name, s, false, cost); }
                    (cost, s.stretches as f64 / frames, ms(s.longest), format!("{name}{tag}"))
                }),
        );
        let mut gap = |s: Sum, name: String| {
            if s.stretches > 0 {
                if let Some(p) = &mut c23 { p.observe(queue, &name, s, true, ms(s.ticks) / frames); }
                all.push((ms(s.ticks) / frames, s.stretches as f64 / frames, ms(s.longest), name));
            }
        };
        gap(gaps.all, format!("{BETWEEN}{tag}"));
        gap(gaps.inside, format!("{BETWEEN}: lists of one submission{tag}"));
        gap(gaps.unsent, format!("{BETWEEN}: a submission not yet sent{tag}"));
        gap(gaps.sent, format!("{BETWEEN}: a submission sent and not begun{tag}"));
        for (behind, s) in gaps.sent_behind.into_iter().enumerate() {
            if s.stretches > 0 {
                let (late, lead) = (gaps.sent_late[behind], gaps.sent_lead[behind]);
                stood.push(format!(
                    "{}{tag} {:.3} ms in {:.1} stretches, of them {:.3} ms in {:.1} before a submission sent under \
                     {SENT_LATE_MS} ms before the list ahead of it ended or after; {:.1} were sent before that, by {:.2} \
                     ms on average and {:.2} at most",
                    behind_name(behind as u8),
                    ms(s.ticks) / frames,
                    s.stretches as f64 / frames,
                    ms(late.ticks) / frames,
                    late.stretches as f64 / frames,
                    lead.stretches as f64 / frames,
                    ms(lead.ticks) / lead.stretches.max(1) as f64,
                    ms(lead.longest),
                ));
            }
            gap(s, format!("{BETWEEN}: a submission sent and not begun, {}{tag}", behind_name(behind as u8)));
        }
        gap(gaps.unknown, format!("{BETWEEN}: when a submission was sent not read{tag}"));
        // What the read-backs of all the lists took, by those measured.
        let mut read = std::mem::take(&mut *READ_BACKS[queue].lock().unwrap_or_else(|e| e.into_inner()));
        (read.ticks, read.stretches) = (read.ticks * PROBE_EVERY, read.stretches * PROBE_EVERY);
        gap(read, format!("{BETWEEN}: the lists' read-backs of their timestamps, by one in {PROBE_EVERY} measured{tag}"));
        if queue == crate::queues::GRAPHICS {
            let mut after: Vec<(String, Sum)> = gaps.after.into_iter().collect();
            after.sort_by_key(|(_, s)| std::cmp::Reverse(s.ticks));
            for (name, s) in after.into_iter().take(3) {
                gap(s, format!("{BETWEEN}: a list the queue had and not begun, after {name}"));
            }
        }
    }
    all.sort_by(|a, b| b.0.total_cmp(&a.0));
    let heaviest: Vec<String> =
        all.iter().take(40).map(|(ms, n, longest, name)| format!("{name} {ms:.3} ({n:.1}, {longest:.3})")).collect();
    let mut last_stage: Vec<(String, f64)> = last_stage.into_iter().collect();
    last_stage.sort_by(|a, b| b.1.total_cmp(&a.1));
    let draws: Vec<String> = last_stage.iter().take(30).map(|(name, ms)| format!("{name} {ms:.3}")).collect();
    tracing::info!(
        "the card's time by what ran (LARP_CARD_TIMES), per frame over {frames:.0} frames: graphics queue {:.2} ms in {} kinds, compute \
         queue {:.2} ms in {} kinds, {:.1} marks not taken (list full); the heaviest as ms a frame (stretches a \
         frame, the longest stretch in ms): {}; the draws of all pipelines by their last stage's program (the pixel \
         program where there is one), the heaviest thirty of {} as ms a frame: {}",
        queues[0].0,
        queues[0].1,
        queues[1].0,
        queues[1].1,
        FULL.swap(0, Ordering::Relaxed) as f64 / frames,
        heaviest.join("; "),
        last_stage.len(),
        draws.join("; ")
    );
    if let Some(mut p) = c23 {
        tracing::info!("hnh c23 families v1 {}", p.encode(&all));
    }
    hnh_etapes::dire(frames);
    hnh_fonctions::dire(frames, clocks);
    hnh_frise::dire(clocks);
    crate::framewaits::report(frames);
    crate::tablefill::report(frames);
    crate::descriptor::stage::ways::report(frames);
    if !stood.is_empty() {
        tracing::info!(
            "the time submissions stood sent and not begun (LARP_CARD_TIMES), per frame over {frames:.0} frames, by the \
             waits put on their queue ahead of them: {}",
            stood.join("; ")
        );
    }
    if state >= SAMPLE_REST {
        // Sampled: the fed heap's copies by where they lie, over the frames
        // measured (`crate::heapfeed::line` leaves them out then).
        crate::heapfeed::lie_line(frames);
        tracing::info!(
            "the card's time sampled (LARP_CARD_TIMES=echantillon:{}, HNH): {frames:.0} frames measured of {} presented \
             since the last report; the time between lists is counted between two measured lists that ran one after \
             the other: a list without timestamps ran between two measured ones {} times on the graphics queue and {} on \
             the compute queue, that time not counted",
            EVERY.load(Ordering::Relaxed),
            PRESENTED.swap(0, Ordering::Relaxed),
            lost[0],
            lost[1],
        );
    }
    if os10 {
        os10_report(&genres, clocks);
    }
}

/// HNH (OS-10): the genres of the kinds of work ([`genre`]).
const GENRES: usize = 5;
const GENRE_NAMES: [&str; GENRES] = ["draws", "dispatches", "list starts", "layer's own", "other"];

/// The genre of the kind of work `name` (a mark's): draws (by pipeline),
/// dispatches (a compute program), the list's start before its first draw
/// or dispatch ([`START`]), work of the layer's own, other.
fn genre(name: &str) -> usize {
    if name.starts_with("draws") {
        0
    } else if name == "dispatches" || name.starts_with("compute ") || name.contains("[compute ") {
        1
    } else if name == START {
        2
    } else if name.starts_with("layer: ") {
        3
    } else {
        4
    }
}

/// HNH (OS-10), with the report and its sample's frames over: per kind of
/// frame the lists' time and timestamps, the title's barrier calls by
/// scope and the barriers added, a frame; then `genres`, the dense frames'
/// kinds by genre (ms and stretches a frame, per queue). `clocks`: the
/// queues' ticks a second (0: not read). The counts start again.
fn os10_report(genres: &[[(f64, f64); GENRES]; 2], clocks: [u64; 2]) {
    let mut kinds = Vec::with_capacity(MODES);
    for (at, name) in MODE_NAMES.iter().enumerate() {
        let frames = OS10_FRAMES[at].swap(0, Ordering::Relaxed);
        let per = frames.max(1) as f64;
        let mut queue = [(0.0, 0.0, 0.0); 2];
        for (q, lists) in OS10_LISTS[at].iter().enumerate() {
            let [ticks, count, stretches] = [0, 1, 2].map(|i| lists[i].swap(0, Ordering::Relaxed));
            let ms = if clocks[q] != 0 { ticks as f64 * 1e3 / clocks[q] as f64 } else { 0.0 };
            // (Timestamps: a list's stretches and one.)
            queue[q] = (ms / per, count as f64 / per, (stretches + count) as f64 / per);
        }
        let calls: Vec<String> =
            OS10_CALLS[at].iter().map(|c| format!("{:.1}", c.swap(0, Ordering::Relaxed) as f64 / per)).collect();
        // (Added: those placed; a folded list's apart.)
        let added = OS10_ADDED[at].swap(0, Ordering::Relaxed);
        let folded = OS10_FOLDED[at].swap(0, Ordering::Relaxed).min(added);
        kinds.push(format!(
            "{name}: {frames} frames, graphics queue {:.3} ms in {:.1} lists and {:.1} timestamps, compute queue {:.3} ms \
             in {:.1} lists, title barrier calls {}, full barriers added {:.1} (and {:.1} not placed, their list folded)",
            queue[0].0,
            queue[0].1,
            queue[0].2,
            queue[1].0,
            queue[1].1,
            calls.join("/"),
            (added - folded) as f64 / per,
            folded as f64 / per,
        ));
    }
    let by_genre = |q: usize| -> String {
        let parts: Vec<String> =
            GENRE_NAMES.iter().zip(&genres[q]).map(|(n, (ms, s))| format!("{n} {ms:.3} ({s:.1})")).collect();
        parts.join(", ")
    };
    tracing::info!(
        "the card's time, OS-10 (LARP_HNH_OS10, HNH), k={}, cap {ADDED_MOST} full barriers added a frame (after: none \
         behind a call of all or a wait), a frame of each kind measured (lists from their first \
         timestamp to their last; title barrier calls by scope: {SCOPE_NAMES}): {}; the dense frames by genre, ms \
         (stretches) a frame, graphics queue: {}; compute queue: {}",
        OS10_K.load(Ordering::Relaxed),
        kinds.join("; "),
        by_genre(0),
        by_genre(1),
    );
}

/// What the name of a graphics pipeline's work starts with ([`pipeline`];
/// [`report`] finds the draws by it).
const DRAWS: &str = "draws: ";

/// What a pipeline's work goes under: its programs, each by [`program`]
/// and joined by " + ". Made once per pipeline and kept.
pub(crate) fn pipeline(p: &crate::pipeline::host::HostPipeline) -> Cow<'static, str> {
    Cow::Borrowed(p.card_name.get_or_init(|| {
        let programs: Vec<Cow<'static, str>> = p.stages.iter().map(|s| program(s.shader.stage, &s.shader.hash)).collect();
        let text = match (p.compute, programs.is_empty()) {
            (true, true) => "dispatches".to_owned(),
            (true, false) => programs.join(" + "),
            (false, true) => "draws".to_owned(),
            (false, false) => format!("{DRAWS}{}", programs.join(" + ")),
        };
        let name: &'static str = Box::leak(text.into_boxed_str());
        // HNH: known apart in the order of the card's work.
        if p.stages.iter().any(|s| s.plan.structures || s.heap_structures) {
            hnh_frise::lance_des_rayons(name);
        }
        // HNH: what it does, by the names the title gives its programs.
        if summed() {
            hnh_fonctions::apprendre(name, p.stages.iter().map(|s| (s.shader.hash.as_str(), s.shader.container())));
        }
        name
    }))
}

/// A program's name in a mark: the name the names file gives its hash
/// (`LARP_SHADER_NAMES`: a file of lines `hash<TAB>name`, read once),
/// else its stage and hash. With the sums on, the stage and hash follow a
/// name: the sums are read to find a program by.
pub(crate) fn program(stage: &str, hash: &str) -> Cow<'static, str> {
    static NAMES: OnceLock<std::collections::HashMap<String, String>> = OnceLock::new();
    let names = NAMES.get_or_init(|| {
        let text = std::env::var_os("LARP_SHADER_NAMES").and_then(|path| std::fs::read_to_string(path).ok());
        text.iter()
            .flat_map(|t| t.lines())
            .filter_map(|line| {
                let mut columns = line.split('\t');
                let (hash, name) = (columns.next()?, columns.next()?);
                (!name.is_empty()).then(|| (hash.to_owned(), name.to_owned()))
            })
            .collect()
    });
    match names.get(hash) {
        Some(name) if summed() => Cow::Owned(format!("{name} [{stage} {hash}]")),
        Some(name) => Cow::Owned(name.clone()),
        None => Cow::Owned(format!("{stage} {hash}")),
    }
}

/// HNH build (task 132): the sampled sums' pure parts, off the card.
#[cfg(test)]
mod hnh_sonde_tests {
    use super::*;

    #[test]
    fn the_variable_reads_as_vodka_and_echantillon() {
        // VODKA's values, unchanged: unset, empty and 0 nothing; any other every frame.
        for (value, every) in [(None, 0), (Some(""), 0), (Some("0"), 0), (Some("1"), 1), (Some("yes"), 1), (Some(" 0"), 1)] {
            assert_eq!(every_of(value), every, "{value:?}");
        }
        // Sampled: one frame in N.
        for (value, every) in [
            ("echantillon:120", 120),
            ("ECHANTILLON:60", 60),
            ("echantillon=240", 240),
            (" echantillon: 30 ", 30),
            ("echantillon:2", 2),
            ("echantillon:1", 1),
            ("echantillon:0", 600),
            ("echantillon:abc", EVERY_DEFAULT),
            ("echantillon", EVERY_DEFAULT),
            ("echantillon:99999999999", EVERY_DEFAULT),
        ] {
            assert_eq!(every_of(Some(value)), every, "{value}");
        }
    }

    #[test]
    fn one_frame_in_n_then_its_tail_then_rest() {
        let states: Vec<u8> = (1..=360).map(|n| phase_state(n, 120)).collect();
        for (i, &s) in states.iter().enumerate() {
            let n = i as u64 + 1;
            let want = match n % 120 {
                0 => SAMPLE_ON,
                1..=6 => SAMPLE_TAIL,
                _ => SAMPLE_REST,
            };
            assert_eq!(s, want, "present {n}");
        }
        assert_eq!(states.iter().filter(|&&s| s == SAMPLE_ON).count(), 3);
        // So few between two that the tail shrinks: never into the next.
        assert_eq!((1..=6).map(|n| phase_state(n, 2)).collect::<Vec<_>>(), [
            SAMPLE_REST, SAMPLE_ON, SAMPLE_REST, SAMPLE_ON, SAMPLE_REST, SAMPLE_ON
        ]);
        assert_eq!((1..=6).map(|n| phase_state(n, 3)).collect::<Vec<_>>(), [
            SAMPLE_TAIL, SAMPLE_REST, SAMPLE_ON, SAMPLE_TAIL, SAMPLE_REST, SAMPLE_ON
        ]);
    }

    #[test]
    fn the_hitch_line_marks_the_measured_frame_and_its_tail() {
        let marked: Vec<u64> = (0..=1300).filter(|&n| near_sample(n, 600)).collect();
        let want: Vec<u64> = (600..=606).chain(1200..=1206).collect();
        assert_eq!(marked, want);
        // As many as `phase_state` measures and follows, the tail shrunk too.
        let marked: Vec<u64> = (0..=9).filter(|&n| near_sample(n, 3)).collect();
        assert_eq!(marked, [3, 4, 6, 7, 9]);
        assert_eq!(hitch_mark(), "", "without the variable the line is VODKA's");
    }

    #[test]
    fn a_sampled_list_reads_back_into_64_kib() {
        // A buffer of its own is made in 64 KiB pages: 16 bytes more is two.
        assert_eq!(read_back_bytes(LIMIT_SAMPLED as u32 + 2), 64 << 10);
        assert_eq!(read_back_bytes(LIMIT_SUMMED as u32 + 2), (64 << 10) + 16, "VODKA's, every frame");
        assert_eq!(limit(), LIMIT_ZONES, "without the variable, VODKA's");
    }

    #[test]
    fn the_tail_clock_moves_on_with_ours() {
        use std::time::Duration;
        assert_eq!(clock_after(1_000, 1_000_000_000, Duration::from_micros(5)), 6_000);
        assert_eq!(clock_after(7, 10_000_000, Duration::from_millis(100)), 1_000_007);
        assert_eq!(clock_after(u64::MAX - 1, 1_000_000_000, Duration::from_secs(1)), u64::MAX);
    }

    #[test]
    fn os10_reads_its_variable() {
        for (value, k) in [(None, 0), (Some(""), 0), (Some("0"), 0), (Some(" 0 "), 0), (Some("1"), 1), (Some("3"), 3)] {
            assert_eq!(os10_of(value), k, "{value:?}");
        }
        for value in ["oui", "9", "-1", "pente"] {
            assert_eq!(os10_of(Some(value)), 1, "{value}");
        }
        assert_eq!(on_frames(), 1, "without the variable, one measured frame a sample");
    }

    #[test]
    fn os10_measures_its_frames_in_a_row_then_the_tail() {
        let on = MODES as u64;
        for n in 1..=1300u64 {
            let want = match n % 600 {
                // (None measured before the first sample: the review of 1609564.)
                _ if n < 600 => SAMPLE_REST,
                0..=3 => SAMPLE_ON,
                4..=9 => SAMPLE_TAIL,
                _ => SAMPLE_REST,
            };
            assert_eq!(sample_state(n, 600, on), want, "present {n}");
        }
        // The kinds as `sample_frame` turns them: from the first sample on,
        // one of each a sample, dense first (frames 1 to 3 measured would
        // put the window three ahead: one kind short and one twice).
        for every in [5, 7, 600] {
            let mut window = 0;
            let mut kinds = Vec::new();
            for n in 1..9 * every {
                if sample_state(n, every, on) == SAMPLE_ON {
                    window += 1;
                    kinds.push(mode_of(window, on));
                }
            }
            assert_eq!(kinds.len(), 8 * MODES, "{every}");
            assert_eq!(kinds[0], MODE_DENSE, "{every}");
            for (sample, kinds) in kinds.chunks(MODES).enumerate() {
                let mut sorted = kinds.to_vec();
                sorted.sort_unstable();
                assert_eq!(sorted, [MODE_DENSE, MODE_SPARSE, MODE_AFTER, MODE_BETWEEN], "{every}, sample {sample}");
            }
        }
        // With one a sample, as the sampled sums before OS-10.
        let before = |n: u64, every: u64| match n % every {
            0 => SAMPLE_ON,
            phase if phase <= TAIL.min(every.saturating_sub(2)) => SAMPLE_TAIL,
            _ => SAMPLE_REST,
        };
        for every in [2, 3, 7, 120, 600] {
            for n in 1..=1300u64 {
                assert_eq!(phase_state_with(n, every, 1), before(n, every), "{n} of {every}");
                assert_eq!(phase_state(n, every), before(n, every), "{n} of {every}, without the variable");
                let want = if n < every { SAMPLE_REST } else { before(n, every) };
                assert_eq!(sample_state(n, every, 1), want, "{n} of {every}, as the state goes");
            }
        }
        // As few as the variable allows: one frame of rest, no tail.
        let five: Vec<u8> = (0..5).map(|n| phase_state_with(n, 5, on)).collect();
        assert_eq!(five, [SAMPLE_ON, SAMPLE_ON, SAMPLE_ON, SAMPLE_ON, SAMPLE_REST]);
    }

    #[test]
    fn os10_kinds_turn_from_one_sample_to_the_next() {
        let on = MODES as u64;
        let mut at_place = [[0u32; MODES]; MODES];
        for sample in 0..(2 * on) {
            let kinds: Vec<u8> = (1..=on).map(|p| mode_of(sample * on + p, on)).collect();
            let mut sorted = kinds.clone();
            sorted.sort_unstable();
            assert_eq!(sorted, [MODE_DENSE, MODE_SPARSE, MODE_AFTER, MODE_BETWEEN], "sample {sample}: one of each");
            for (place, &kind) in kinds.iter().enumerate() {
                at_place[place][usize::from(kind - MODE_DENSE)] += 1;
            }
        }
        assert!(at_place.iter().flatten().all(|&n| n == 2), "each kind twice at each place: {at_place:?}");
        assert_eq!(mode_of(1, on), MODE_DENSE);
        assert_eq!(mode_of(1, 1), MODE_DENSE);
        assert_eq!(mode_of(77, 1), MODE_DENSE, "without OS-10 every measured frame is dense");
    }

    #[test]
    fn os10_adds_at_most_128_a_frame_and_only_where_counted() {
        // (Only this test asks for room in an after frame, and none of them
        // presents a frame.)
        let after = usize::from(MODE_AFTER - MODE_DENSE);
        OS10_SPENT[after].store(0, Ordering::Relaxed);
        assert_eq!(ADDED_MOST, 128);
        assert_eq!((0..41).map(|_| os10_room(MODE_AFTER, 3)).sum::<u64>(), 123);
        assert_eq!(os10_room(MODE_AFTER, 8), 5, "up to the cap");
        assert_eq!(os10_room(MODE_AFTER, 1), 0, "then none, until the next sample");
        // Behind a call that recorded some and waits for no more than it says.
        let behind: Vec<usize> = (0..SCOPES).filter(|&s| os10_adds(MODE_AFTER, s)).collect();
        assert_eq!(behind, [1, 2, 3], "not behind a sync of all, nothing, or the title's wait");
        for mode in [MODE_NONE, MODE_DENSE, MODE_SPARSE, MODE_BETWEEN] {
            assert!((0..SCOPES).all(|s| !os10_adds(mode, s)), "{mode}");
        }
        // A folded list's: off the count, once; a list of no after or
        // between frame, none.
        let zones = OnList::default();
        zones.mode.store(MODE_AFTER, Ordering::Relaxed);
        zones.added.store(5, Ordering::Relaxed);
        let before = OS10_FOLDED[after].load(Ordering::Relaxed);
        os10_folded(&zones);
        os10_folded(&zones);
        assert_eq!(OS10_FOLDED[after].load(Ordering::Relaxed) - before, 5);
        zones.mode.store(MODE_SPARSE, Ordering::Relaxed);
        zones.added.store(7, Ordering::Relaxed);
        os10_folded(&zones);
        assert_eq!(zones.added.load(Ordering::Relaxed), 7);
    }

    #[test]
    fn os10_genres_and_scopes() {
        assert_eq!(genre("draws: vertex d166c341988178de + pixel e370f602fa0db9b2"), 0);
        assert_eq!(genre("draws"), 0);
        assert_eq!(genre("compute 052a2316a03b9ba1"), 1);
        assert_eq!(genre("IrradianceCache_Shade [compute a53a7977fe762268]"), 1);
        assert_eq!(genre("dispatches"), 1);
        assert_eq!(genre(START), 2);
        assert_eq!(genre("layer: DLSS upscale"), 3);
        assert_eq!(genre("targets 3"), 4);
        use crate::barriers::{FULL, Global, SYNC_COMPUTE_SHADING, SYNC_COPY, os10_scope};
        let g = |a: u32, b: u32| Global { sync: [a, b], access: [0, 0] };
        assert_eq!(os10_scope(&[], &[]), SCOPE_NOTHING);
        assert_eq!(os10_scope(&[FULL], &[]), 0);
        assert_eq!(os10_scope(&[g(SYNC_COMPUTE_SHADING, SYNC_COMPUTE_SHADING | SYNC_COPY)], &[]), 1);
        assert_eq!(os10_scope(&[g(SYNC_COMPUTE_SHADING, SYNC_COMPUTE_SHADING), g(0, SYNC_COMPUTE_SHADING)], &[]), 2);
        assert_eq!(os10_scope(&[g(SYNC_COMPUTE_SHADING, 0x10)], &[]), 3);
    }

    fn span(start: u64, end: u64, submission: u64, clock: u64, chain: (u64, u64)) -> Span {
        Span { start, end, sent: Sending { submission, clock, behind: 0, extrapolated: false }, last: Cow::Borrowed("x"), chain }
    }

    fn fresh() -> Spans {
        Spans { spans: Vec::new(), reach: 0, last: Cow::Borrowed(""), submission: 0, chain: (0, 0) }
    }

    #[test]
    fn every_frame_counts_every_gap_as_vodka() {
        let mut spans = fresh();
        let landed = vec![
            span(400, 450, 2, 380, (0, 0)),
            span(100, 200, 1, 90, (0, 0)),
            span(250, 300, 1, 90, (0, 0)),
        ];
        let g = gaps_of(&mut spans, landed, 0);
        assert_eq!((g.all.ticks, g.all.stretches), (150, 2));
        assert_eq!(g.inside.ticks, 50);
        assert_eq!((g.unsent.ticks, g.sent.ticks), (80, 20));
        assert_eq!(g.lost, 0);
        assert_eq!((spans.reach, spans.submission), (450, 2));
        // The next report goes on from where this one reached.
        let g = gaps_of(&mut spans, vec![span(470, 480, 2, 380, (0, 0))], 0);
        assert_eq!((g.all.ticks, g.inside.ticks, g.lost), (20, 20, 0));
    }

    #[test]
    fn sampled_counts_only_inside_a_chain() {
        let mut spans = fresh();
        let landed = vec![
            span(100, 200, 1, 90, (1, 0)),
            span(250, 300, 1, 90, (1, 0)),
            // A list without timestamps ran here (the queue's chain moved on).
            span(400, 450, 2, 380, (1, 1)),
            span(460, 500, 2, 380, (1, 1)),
            // The next measured frame, far later: never a gap to it.
            span(100_000, 100_100, 9, 99_000, (2, 7)),
            span(100_150, 100_200, 9, 99_000, (2, 7)),
        ];
        let g = gaps_of(&mut spans, landed, 0);
        assert_eq!((g.all.ticks, g.all.stretches), (50 + 10 + 50, 3));
        assert_eq!(g.lost, 1);
        assert_eq!((spans.reach, spans.chain), (100_200, (2, 7)));
    }
}
