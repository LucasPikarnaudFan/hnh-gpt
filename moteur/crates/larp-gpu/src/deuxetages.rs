//! HNH build (team Processeur, P1 "deux etages", 14 Dec. 2026; GPL-3.0-or-later
//! like the rest of this crate): `LARP_HNH_DEUX_ETAGES`, off by default.
//!
//! Step 1, the counts: what the layer still makes the title's threads do or
//! wait for. VODKA's hitch line counts the layer's waits wherever they
//! happen: under `LARP_SUBMIT_AHEAD` a submission's preparation runs on
//! `larp-submit-ahead` (`crate::submitahead`) and is still counted there, so
//! no line says what is left on the title's thread. Here every microsecond
//! the title's threads spend in the layer's queue calls (ExecuteCommandLists,
//! Signal, Wait, the present, a queue's release), in its fence waits with no
//! event, in its frame clock and in its list calls not written down
//! (`crate::list::thin`'s `for_external`) goes to one [`Kind`], by exclusive
//! time: a measure inside another is taken out of the outer one's.
//!
//! Places ([`Place`]): the title's thread that presents (its submitting
//! thread: its frames are counted one by one, [`frame_done`]), the title's
//! other threads, and `larp-submit-ahead`.
//!
//! Reported: a line every five seconds ([`line`], beside VODKA's frame
//! line), and the frame's own figures on each hitch line ([`hitch_mark`]).
//!
//! On with `LARP_HNH_DEUX_ETAGES` (`1`, `on`, `true`, `compter` or a step's
//! word) only, not with the latency report's `LARP_HNH_LATENCE=1` (review of
//! lot 2, m1). Off: each call reads a `OnceLock` once, nothing else.
//!
//! Step 2, `envoi` ([`envoi`], with `LARP_SUBMIT_AHEAD=1`): a submission of
//! lists written down returns once they are closed; the wait for their
//! translation goes to `larp-submit-ahead`, before the detach
//! (`crate::queue`'s `submit_behind`).
//!
//! Step 3, `presentation` ([`presentation`], with step 2): the present is
//! made on `larp-submit-ahead` behind the frame's submissions, Reflex's
//! present markers with it; the title's thread waits only, at its next
//! present, for the one before ([`Kind::PresentBefore`]).

use std::cell::Cell;
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering::Relaxed};
use std::sync::{Mutex, OnceLock};
use std::time::Instant;

/// What `LARP_HNH_DEUX_ETAGES` asks for.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Asked {
    /// The counts (step 1).
    pub(crate) count: bool,
    /// The translation waited for on `larp-submit-ahead` (step 2).
    pub(crate) envoi: bool,
    /// The present made on `larp-submit-ahead`, without a drain (step 3,
    /// with step 2).
    pub(crate) presentation: bool,
    /// The queues' Signal and Wait always on `larp-submit-ahead`, and what
    /// a processor signal releases (step 4, with step 2).
    pub(crate) reste: bool,
}

/// The switch's words (any of `,`, `+`, `;` or spaces between them):
/// `1`, `on`, `true`, `oui`, `tout`: everything there is; `compter`: the
/// counts; `envoi`: the translation waited for on `larp-submit-ahead`, and
/// the counts; `presentation`: the present made there too, with `envoi`;
/// `reste`: the queues' Signal and Wait always there, and what a processor
/// signal releases, with `envoi`; `0`, `off`, `false`, `non` or nothing:
/// nothing. The words not known come back too, to be said.
fn parse(value: Option<&str>) -> (Asked, Vec<String>) {
    let mut asked = Asked::default();
    let mut unknown = Vec::new();
    let Some(value) = value else { return (asked, unknown) };
    for word in value.split([',', '+', ';', ' ']).map(str::trim).filter(|w| !w.is_empty()) {
        match word.to_ascii_lowercase().as_str() {
            "1" | "on" | "true" | "oui" | "tout" | "all" => {
                asked.count = true;
                asked.envoi = true;
                asked.presentation = true;
                asked.reste = true;
            }
            "compter" | "count" => asked.count = true,
            "envoi" | "send" => {
                asked.count = true;
                asked.envoi = true;
            }
            "presentation" | "present" => {
                asked.count = true;
                asked.envoi = true;
                asked.presentation = true;
            }
            "reste" | "rest" => {
                asked.count = true;
                asked.envoi = true;
                asked.reste = true;
            }
            "0" | "off" | "false" | "non" => {}
            _ => unknown.push(word.to_owned()),
        }
    }
    (asked, unknown)
}

/// The switch, read once (and said once).
fn asked() -> Asked {
    static ASKED: OnceLock<Asked> = OnceLock::new();
    *ASKED.get_or_init(|| {
        let value = std::env::var("LARP_HNH_DEUX_ETAGES").ok();
        let (asked, unknown) = parse(value.as_deref());
        if !unknown.is_empty() {
            tracing::warn!(?unknown, "deux etages (HNH, LARP_HNH_DEUX_ETAGES): words not known, left out");
        }
        if value.is_some() {
            tracing::info!(
                value = value.as_deref().unwrap_or(""),
                count = asked.count,
                envoi = asked.envoi,
                presentation = asked.presentation,
                reste = asked.reste,
                "deux etages (HNH, LARP_HNH_DEUX_ETAGES): what the layer leaves on the title's threads is counted, a line \
                 every 5 s; envoi: a submission's translation is waited for on larp-submit-ahead; presentation: the \
                 present is made there too, the title's thread waiting only for the present before; reste: the queues' \
                 Signal and Wait always there, and what a processor signal releases"
            );
        }
        asked
    })
}

/// Step 2 (`envoi`): a title submission of lists written down returns once
/// they are closed; `larp-submit-ahead` waits for their translation
/// (`crate::queue`'s `submit_behind`). Only with `LARP_SUBMIT_AHEAD=1` (said
/// once otherwise).
#[inline]
pub(crate) fn envoi() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| {
        if !asked().envoi {
            return false;
        }
        let ahead = crate::submitahead::on();
        if !ahead {
            tracing::warn!(
                "deux etages (HNH, LARP_HNH_DEUX_ETAGES): envoi needs LARP_SUBMIT_AHEAD=1, which is off: submissions \
                 wait for their translation on the title's thread, as before"
            );
        }
        ahead
    })
}

/// Step 3 (`presentation`, with step 2): the title's present returns without
/// a drain; `larp-submit-ahead` makes it behind the frame's submissions, and
/// the title's thread waits, at its next present, for this one to be made
/// (`crate::queue`'s `present_behind`). Not for a present of frame
/// generation, Streamline's or Intel's swap chain or Frame Warp
/// (`crate::queue`'s `plain_present`).
#[inline]
pub(crate) fn presentation() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| asked().presentation && envoi())
}

/// Step 4 (`reste`, with step 2): the queues' Signal and Wait always go to
/// `larp-submit-ahead` (not only while it has calls), and what a processor
/// signal of the title's releases runs there (`crate::fence`'s `signal`): no
/// held submission is prepared on a title's thread from them.
#[inline]
pub(crate) fn reste() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| asked().reste && envoi())
}

/// Whether the counts are on: with the switch only. HNH build (review of
/// lot 2, m1): no longer with the latency report (`LARP_HNH_LATENCE=1`)
/// too, so that a run without `LARP_HNH_DEUX_ETAGES` counts nothing, and
/// `compter` is measured against nothing with the latency report on both
/// sides.
#[inline]
pub(crate) fn counting() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| asked().count)
}

/// Where the time of the title's threads in the layer goes. Exclusive: a
/// kind measured inside another is taken out of the outer one's.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(usize)]
pub(crate) enum Kind {
    /// A submission waits for the threads that translate the title's lists
    /// (`larp-list-*`), asleep.
    ThinWait = 0,
    /// A submission translates one of its lists itself (taken from the
    /// translating threads' line).
    ThinSelf = 1,
    /// The rest of a submission's translation wait: closing its lists'
    /// recordings, putting them first, naming the lists of ours.
    ThinRest = 2,
    /// Taking the lists' host sides for `larp-submit-ahead`
    /// (`crate::queue::Ahead::take`) and frame generation's note: on the
    /// title's thread, or with `envoi` on `larp-submit-ahead`.
    Take = 3,
    /// Waiting for room in `larp-submit-ahead`'s full line.
    FullLine = 4,
    /// Preparing and sending a submission on the calling thread (without
    /// `LARP_SUBMIT_AHEAD`, a null queue's).
    Prepare = 5,
    /// Running what waiting queues hold (`crate::queue::release_held`).
    Held = 6,
    /// The present's wait for every call queued for `larp-submit-ahead`.
    DrainPresent = 7,
    /// The other waits for the queued calls: a fence wait with no event, a
    /// queue's release, a null queue's submission.
    DrainOther = 8,
    /// The host's present: the picture's copy, the layer's panel, the swap
    /// chain's Present.
    HostPresent = 9,
    /// The present's wait for the present before (steps to come).
    PresentBefore = 10,
    /// The rest of the title's queue calls (Signal, Wait, a release, what a
    /// submission does around the kinds above).
    CallRest = 11,
    /// A list call not written down that waits for the translation so far
    /// (`for_external`).
    External = 12,
    /// Not the layer's own work: a fence wait with no event, until the
    /// fence has its value (after the drain and the settle).
    FenceWait = 13,
    /// Mostly the card's time: at a fence wait with no event, waiting for
    /// every flight sent to the card to land (`crate::host::settle_for_fence`,
    /// its lock with it).
    Settle = 14,
    /// Not the layer's own work: the frame clock's waits (origin and flip
    /// events), the frame rate cap.
    FrameClock = 15,
}

const KINDS: usize = 16;
/// The kinds before this one are the layer's work.
const LAYER: usize = Kind::FenceWait as usize;
const NAMES: [&str; KINDS] = [
    "thin_wait",
    "thin_self",
    "thin_rest",
    "take",
    "full_line",
    "prepare",
    "held",
    "drain_present",
    "drain_other",
    "host_present",
    "present_before",
    "call_rest",
    "external",
    "fence_wait",
    "settle",
    "frame_clock",
];

/// Where a measure is taken.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(usize)]
enum Place {
    /// The title's thread that presents: its submitting thread.
    Title = 0,
    /// The title's other threads (and a thread before it is known).
    Other = 1,
    /// `larp-submit-ahead`.
    Worker = 2,
}
const PLACES: usize = 3;

/// Per place and kind since the last line: measures, microseconds.
static STATS: [[[AtomicU64; 2]; KINDS]; PLACES] = [const { [const { [const { AtomicU64::new(0) }; 2] }; KINDS] }; PLACES];
/// The thread that presents, since its last frame ([`frame_done`]):
/// microseconds per kind, and submissions.
static FRAME: [AtomicU64; KINDS] = [const { AtomicU64::new(0) }; KINDS];
static FRAME_SUBMITS: AtomicU64 = AtomicU64::new(0);

/// Measures in measures, at most (more: the inner ones stay in the outer).
const DEPTH: usize = 4;

/// A thread's open measures: how deep, and per level the microseconds of
/// the measures inside it; and the thread's place.
#[derive(Clone, Copy, Debug)]
struct Stack {
    place: Place,
    top: u8,
    inside: [u64; DEPTH],
}

impl Stack {
    const fn new() -> Self {
        Stack { place: Place::Other, top: 0, inside: [0; DEPTH] }
    }

    /// Opens a level: a call of the title's (`call`) anywhere, another
    /// measure only inside one, or on `larp-submit-ahead`. The level, or
    /// none.
    fn open(&mut self, call: bool) -> Option<u8> {
        if !call && self.top == 0 && self.place != Place::Worker {
            return None;
        }
        if usize::from(self.top) >= DEPTH {
            return None;
        }
        self.inside[usize::from(self.top)] = 0;
        self.top += 1;
        Some(self.top)
    }

    /// Closes `level` (the last opened), `total` microseconds long: its
    /// own microseconds, the inner ones taken out; the level above it gets
    /// them all.
    fn close(&mut self, level: u8, total: u64) -> u64 {
        debug_assert_eq!(level, self.top, "measures close in the reverse order of their opening");
        let i = usize::from(level.max(1) - 1);
        let own = total.saturating_sub(self.inside[i]);
        self.top = level.saturating_sub(1);
        if i > 0 {
            self.inside[i - 1] += total;
        }
        own
    }
}

thread_local! {
    static STACK: Cell<Stack> = const { Cell::new(Stack::new()) };
}

fn add(place: Place, kind: Kind, us: u64, n: u64) {
    let s = &STATS[place as usize][kind as usize];
    s[0].fetch_add(n, Relaxed);
    s[1].fetch_add(us, Relaxed);
    if place == Place::Title {
        FRAME[kind as usize].fetch_add(us, Relaxed);
    }
}

/// A measure under way ([`call`], [`measure`]): closed when dropped.
pub(crate) struct Measure(Option<(Kind, Instant, u8)>);

fn open(kind: Kind, call: bool) -> Measure {
    if !counting() {
        return Measure(None);
    }
    let level = STACK
        .try_with(|s| {
            let mut stack = s.get();
            let level = stack.open(call);
            s.set(stack);
            level
        })
        .ok()
        .flatten();
    Measure(level.map(|level| (kind, Instant::now(), level)))
}

impl Drop for Measure {
    fn drop(&mut self) {
        let Some((kind, began, level)) = self.0 else { return };
        let total = began.elapsed().as_micros() as u64;
        let Ok((place, own)) = STACK.try_with(|s| {
            let mut stack = s.get();
            let own = stack.close(level, total);
            s.set(stack);
            (stack.place, own)
        }) else {
            return;
        };
        add(place, kind, own, 1);
    }
}

/// A call of the title's into the layer, on its own thread: what the
/// measures inside it do not take goes to `rest`.
#[inline]
pub(crate) fn call(rest: Kind) -> Measure {
    open(rest, true)
}

/// A part of a call ([`call`]), or of `larp-submit-ahead`'s work.
#[inline]
pub(crate) fn measure(kind: Kind) -> Measure {
    open(kind, false)
}

/// The calls not written down ([`Kind::External`]) by the method that made
/// them (its place in the source, `#[track_caller]`): a table of
/// [`CALLERS`] places, each claimed once; their calls and microseconds
/// since the last line, by place.
const CALLERS: usize = 64;
static CALLER_AT: [AtomicUsize; CALLERS] = [const { AtomicUsize::new(0) }; CALLERS];
static CALLER_STATS: [[[AtomicU64; 2]; PLACES]; CALLERS] =
    [const { [const { [const { AtomicU64::new(0) }; 2] }; PLACES] }; CALLERS];
/// Calls of a method the table had no room for.
static CALLERS_FULL: AtomicU64 = AtomicU64::new(0);

/// The slot of `at` in [`CALLER_AT`], claimed if new; none if the table is full.
fn caller_slot(at: usize) -> Option<usize> {
    let start = (at >> 4) % CALLERS;
    for i in 0..CALLERS {
        let slot = (start + i) % CALLERS;
        match CALLER_AT[slot].compare_exchange(0, at, Relaxed, Relaxed) {
            Ok(_) => return Some(slot),
            Err(there) if there == at => return Some(slot),
            Err(_) => {}
        }
    }
    None
}

/// A call not written down ([`external`]): its measure, and its method's.
pub(crate) struct External {
    _measure: Measure,
    of: Option<(&'static std::panic::Location<'static>, Instant)>,
}

/// A call not written down that waits for the translation so far
/// (`crate::list::thin`'s `for_external`), made by the method at `at`.
pub(crate) fn external(at: &'static std::panic::Location<'static>) -> External {
    let measure = call(Kind::External);
    let of = measure.0.is_some().then(|| (at, Instant::now()));
    External { _measure: measure, of }
}

impl Drop for External {
    fn drop(&mut self) {
        let Some((at, began)) = self.of else { return };
        let us = began.elapsed().as_micros() as u64;
        let place = STACK.try_with(|s| s.get().place).unwrap_or(Place::Other);
        match caller_slot(std::ptr::from_ref(at) as usize) {
            Some(slot) => {
                let s = &CALLER_STATS[slot][place as usize];
                s[0].fetch_add(1, Relaxed);
                s[1].fetch_add(us, Relaxed);
            }
            None => {
                CALLERS_FULL.fetch_add(1, Relaxed);
            }
        }
    }
}

/// The methods whose calls not written down took the most time since the
/// last line (taken), at most `most`: by place, ms and calls a frame.
fn callers(per: f64, most: usize) -> String {
    let mut all: Vec<(u64, String)> = Vec::new();
    for slot in 0..CALLERS {
        let at = CALLER_AT[slot].load(Relaxed);
        if at == 0 {
            continue;
        }
        let s: [[u64; 2]; PLACES] = std::array::from_fn(|p| std::array::from_fn(|i| CALLER_STATS[slot][p][i].swap(0, Relaxed)));
        let us: u64 = s.iter().map(|p| p[1]).sum();
        if s.iter().all(|p| p[0] == 0) {
            continue;
        }
        // SAFETY: the address of a `&'static Location` ([`external`]).
        let location = unsafe { &*(at as *const std::panic::Location<'static>) };
        let file = location.file().rsplit(['/', '\\']).next().unwrap_or(location.file());
        let places = ["title", "other", "worker"]
            .iter()
            .zip(s)
            .filter(|(_, p)| p[0] > 0)
            .map(|(name, p)| format!("{name} {:.3}/{:.1}", p[1] as f64 / 1e3 / per, p[0] as f64 / per))
            .collect::<Vec<_>>()
            .join(", ");
        all.push((us, format!("{file}:{} ({places})", location.line())));
    }
    all.sort_by(|a, b| b.0.cmp(&a.0));
    let full = CALLERS_FULL.swap(0, Relaxed);
    let mut text = all.into_iter().take(most).map(|(_, t)| t).collect::<Vec<_>>().join("; ");
    if full > 0 {
        text.push_str(&format!("; {full} calls of methods past the table's {CALLERS}"));
    }
    if text.is_empty() { "none".to_owned() } else { text }
}

fn set_place(place: Place) {
    let _ = STACK.try_with(|s| {
        let mut stack = s.get();
        stack.place = place;
        s.set(stack);
    });
}

/// The calling thread presents: the title's submitting thread.
#[inline]
pub(crate) fn presenting() {
    if counting() {
        set_place(Place::Title);
    }
}

/// The calling thread is `larp-submit-ahead`.
pub(crate) fn worker() {
    set_place(Place::Worker);
}

/// A title submission (an ExecuteCommandLists) on the calling thread.
#[inline]
pub(crate) fn submitted() {
    if counting() && STACK.try_with(|s| s.get().place == Place::Title).unwrap_or(false) {
        FRAME_SUBMITS.fetch_add(1, Relaxed);
    }
}

/// The last frame's figures, for its hitch line ([`hitch_mark`]): the
/// layer's microseconds, by group, and its submissions.
static LAST: [AtomicU64; MARKS] = [const { AtomicU64::new(0) }; MARKS];
const MARKS: usize = 8;
const MARK_NAMES: [&str; MARKS] = ["layer", "thin", "take", "prep", "drain", "present", "fence", "submits"];

/// A frame's microseconds per kind in the groups of the hitch line: the
/// layer's, translation, taking and room, preparing and held runs, drains
/// and the wait for the present before, the host's present, then (not the
/// layer's) the fence waits with their settles; then its submissions.
fn marks(us: &[u64; KINDS], submits: u64) -> [u64; MARKS] {
    let k = |kind: Kind| us[kind as usize];
    [
        us[..LAYER].iter().sum(),
        k(Kind::ThinWait) + k(Kind::ThinSelf) + k(Kind::ThinRest),
        k(Kind::Take) + k(Kind::FullLine),
        k(Kind::Prepare) + k(Kind::Held),
        k(Kind::DrainPresent) + k(Kind::DrainOther) + k(Kind::PresentBefore),
        k(Kind::HostPresent),
        k(Kind::FenceWait) + k(Kind::Settle),
        submits,
    ]
}

/// The frame times the five-second line sorts its frames into (ms, upper
/// bounds; the last takes the rest).
const BANDS: [u64; 8] = [20, 25, 30, 35, 40, 50, 65, 100];

/// The frames since the last line, as the thread that presents ended them.
struct Window {
    /// When the last frame ended (the first frame has no time).
    ended: Option<Instant>,
    /// Per frame: the layer's microseconds on the thread that presents, and
    /// the time since the frame before.
    layer: Vec<u32>,
    times: Vec<u32>,
    /// Per band of [`BANDS`]: frames, the layer's microseconds.
    bands: [[u64; 2]; BANDS.len() + 1],
    began: Option<Instant>,
}

static WINDOW: Mutex<Window> =
    Mutex::new(Window { ended: None, layer: Vec::new(), times: Vec::new(), bands: [[0; 2]; BANDS.len() + 1], began: None });

fn window() -> std::sync::MutexGuard<'static, Window> {
    WINDOW.lock().unwrap_or_else(|e| e.into_inner())
}

fn band(time_us: u64) -> usize {
    BANDS.iter().position(|&ms| time_us < ms * 1000).unwrap_or(BANDS.len())
}

impl Window {
    fn frame(&mut self, now: Instant, layer: u64) {
        let time = self.ended.replace(now).map(|t| now.saturating_duration_since(t).as_micros() as u64);
        self.began.get_or_insert(now);
        self.layer.push(layer.min(u64::from(u32::MAX)) as u32);
        if let Some(time) = time {
            self.times.push(time.min(u64::from(u32::MAX)) as u32);
            let b = &mut self.bands[band(time)];
            b[0] += 1;
            b[1] += layer;
        }
    }
}

/// The thread that presents ends a frame (each present, at the point where
/// the present itself begins): its figures go to the hitch line and the
/// five-second line.
pub(crate) fn frame_done() {
    if !counting() {
        return;
    }
    let now = Instant::now();
    let us: [u64; KINDS] = std::array::from_fn(|i| FRAME[i].swap(0, Relaxed));
    let submits = FRAME_SUBMITS.swap(0, Relaxed);
    let m = marks(&us, submits);
    for (last, v) in LAST.iter().zip(m) {
        last.store(v, Relaxed);
    }
    window().frame(now, m[0]);
}

/// What the hitch line adds (`crate::host`'s frame meter): the last frame's
/// figures on the title's thread that presents, ms ([`MARK_NAMES`] with
/// `title_` before them); nothing with the counts off.
pub(crate) struct Mark(Option<[u64; MARKS]>);

pub(crate) fn hitch_mark() -> Mark {
    Mark(counting().then(|| std::array::from_fn(|i| LAST[i].load(Relaxed))))
}

impl std::fmt::Display for Mark {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let Some(m) = self.0 else { return Ok(()) };
        for (i, (name, v)) in MARK_NAMES.iter().zip(m).enumerate() {
            if i + 1 == MARKS {
                write!(f, " title_{name}={v}")?;
            } else {
                write!(f, " title_{name}_ms={:.1}", v as f64 / 1e3)?;
            }
        }
        Ok(())
    }
}

/// The value at `share` (0 to 1) of `sorted`, in ms.
fn at(sorted: &[u32], share: f64) -> f64 {
    if sorted.is_empty() {
        return 0.0;
    }
    f64::from(sorted[((sorted.len() - 1) as f64 * share).round() as usize]) / 1e3
}

/// The five-second line (with VODKA's frame line, `crate::host`).
pub(crate) fn line() {
    if !counting() {
        return;
    }
    let (mut layer, mut times, bands, secs) = {
        let mut w = window();
        let secs = w.began.take().map_or(0.0, |b| b.elapsed().as_secs_f64());
        (std::mem::take(&mut w.layer), std::mem::take(&mut w.times), std::mem::take(&mut w.bands), secs)
    };
    let s: [[[u64; 2]; KINDS]; PLACES] =
        std::array::from_fn(|p| std::array::from_fn(|k| std::array::from_fn(|i| STATS[p][k][i].swap(0, Relaxed))));
    let frames = layer.len();
    if frames == 0 {
        return;
    }
    let per = frames as f64;
    layer.sort_unstable();
    times.sort_unstable();
    let total = layer.iter().map(|&us| u64::from(us)).sum::<u64>() as f64 / 1e3 / per;
    let kinds = |p: Place, from: usize, to: usize| {
        (from..to)
            .filter(|&k| p == Place::Title || s[p as usize][k][0] > 0)
            .map(|k| {
                let [n, us] = s[p as usize][k];
                format!("{}={:.3}/{:.1}", NAMES[k], us as f64 / 1e3 / per, n as f64 / per)
            })
            .collect::<Vec<_>>()
            .join(" ")
    };
    let sum = |p: Place| s[p as usize][..LAYER].iter().map(|k| k[1]).sum::<u64>() as f64 / 1e3 / per;
    let banded = bands
        .iter()
        .enumerate()
        .filter(|(_, b)| b[0] > 0)
        .map(|(i, b)| {
            let name = match i {
                0 => format!("<{}", BANDS[0]),
                i if i == BANDS.len() => format!(">={}", BANDS[i - 1]),
                i => format!("{}-{}", BANDS[i - 1], BANDS[i]),
            };
            format!("{name}:{}/{:.2}", b[0], b[1] as f64 / 1e3 / b[0] as f64)
        })
        .collect::<Vec<_>>()
        .join(" ");
    tracing::info!(
        "deux etages (HNH, LARP_HNH_DEUX_ETAGES), over {frames} frames in {secs:.1} s: on the title's thread that presents \
         the layer {total:.3} ms a frame (p50 {:.1}, p95 {:.1}, p99 {:.1}, most {:.1}); frames from present to present \
         p50 {:.1}, p99 {:.1}, most {:.1} ms; as ms/calls a frame: {}; not the layer's: {}; the title's other threads \
         {:.3} ms a frame: {}; larp-submit-ahead {:.3} ms a frame: {}; frames by time (ms: frames/the layer's ms a frame): {}; \
         calls not written down by method (ms/calls a frame): {}",
        at(&layer, 0.5),
        at(&layer, 0.95),
        at(&layer, 0.99),
        at(&layer, 1.0),
        at(&times, 0.5),
        at(&times, 0.99),
        at(&times, 1.0),
        kinds(Place::Title, 0, LAYER),
        kinds(Place::Title, LAYER, KINDS),
        sum(Place::Other),
        kinds(Place::Other, 0, KINDS),
        sum(Place::Worker),
        kinds(Place::Worker, 0, KINDS),
        banded,
        callers(per, 8),
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_switch_words() {
        let a = |v: &str| parse(Some(v)).0;
        assert_eq!(parse(None).0, Asked::default());
        for v in ["1", " on ", "TRUE", "oui", "tout", "compter", "Compter", "envoi"] {
            assert!(a(v).count, "{v}");
        }
        for v in ["", "0", "off", "false", "non"] {
            assert_eq!(a(v), Asked::default(), "{v}");
        }
        for v in ["1", "tout", "envoi", "compter,envoi", "compter + ENVOI"] {
            assert!(a(v).envoi, "{v}");
        }
        assert!(!a("compter").envoi, "the counts alone move nothing");
        for v in ["1", "tout", "presentation", "compter,presentation"] {
            let asked = a(v);
            assert!(asked.presentation && asked.envoi && asked.count, "{v}");
        }
        assert!(!a("envoi").presentation, "step 2 alone keeps the present where it was");
        assert!(!a("envoi").reste && !a("presentation").reste);
        for v in ["1", "tout", "reste", "compter,reste"] {
            let asked = a(v);
            assert!(asked.reste && asked.envoi && asked.count, "{v}");
        }
        let (asked, unknown) = parse(Some("compter, quoi"));
        assert!(asked.count);
        assert!(!asked.envoi);
        assert_eq!(unknown, ["quoi"]);
    }

    /// Measures inside a call are taken out of it; deeper ones out of the
    /// one around them; past the depth they stay in the outer one.
    #[test]
    fn exclusive_times() {
        let mut s = Stack::new();
        // A measure out of any call is not taken, except on the worker.
        assert_eq!(s.open(false), None);
        let call = s.open(true).unwrap();
        let inner = s.open(false).unwrap();
        let deepest = s.open(false).unwrap();
        assert_eq!(s.close(deepest, 100), 100);
        assert_eq!(s.close(inner, 300), 200);
        let other = s.open(false).unwrap();
        assert_eq!(s.close(other, 50), 50);
        assert_eq!(s.close(call, 1000), 650);
        assert_eq!(s.top, 0);
        let levels: Vec<u8> = (0..DEPTH).map(|i| s.open(i == 0).unwrap()).collect();
        assert_eq!(s.open(false), None, "past the depth");
        for level in levels.into_iter().rev() {
            s.close(level, 10);
        }
        assert_eq!(s.top, 0);
        s.place = Place::Worker;
        let top = s.open(false).unwrap();
        assert_eq!(s.close(top, 7), 7);
    }

    /// The methods' table: one slot each, found again, none past its room.
    #[test]
    fn callers_get_a_slot_each() {
        // Addresses no `Location` has (odd), apart from the real ones.
        let a = caller_slot(0x1001).unwrap();
        assert_eq!(caller_slot(0x1001), Some(a));
        let b = caller_slot(0x1001 + (CALLERS << 4)).unwrap();
        assert_ne!(a, b, "the same start, another slot");
        assert_eq!(caller_slot(0x1001 + (CALLERS << 4)), Some(b));
        // The table is shared with the counts: only these two are taken here.
        CALLER_AT[a].store(0, Relaxed);
        CALLER_AT[b].store(0, Relaxed);
    }

    #[test]
    fn hitch_groups_and_text() {
        let mut us = [0u64; KINDS];
        us[Kind::ThinWait as usize] = 1_000;
        us[Kind::ThinSelf as usize] = 500;
        us[Kind::Take as usize] = 200;
        us[Kind::Held as usize] = 300;
        us[Kind::DrainPresent as usize] = 4_000;
        us[Kind::HostPresent as usize] = 600;
        us[Kind::FenceWait as usize] = 7_000;
        us[Kind::Settle as usize] = 460;
        us[Kind::FrameClock as usize] = 9_000;
        let m = marks(&us, 9);
        assert_eq!(m, [6_600, 1_500, 200, 300, 4_000, 600, 7_460, 9], "fence and clock waits are not the layer's");
        let text = Mark(Some(m)).to_string();
        assert_eq!(
            text,
            " title_layer_ms=6.6 title_thin_ms=1.5 title_take_ms=0.2 title_prep_ms=0.3 title_drain_ms=4.0 \
             title_present_ms=0.6 title_fence_ms=7.5 title_submits=9"
        );
        assert_eq!(Mark(None).to_string(), "");
    }

    #[test]
    fn frames_by_band_and_share() {
        assert_eq!(band(0), 0);
        assert_eq!(band(19_999), 0);
        assert_eq!(band(20_000), 1);
        assert_eq!(band(41_000), 5);
        assert_eq!(band(250_000), BANDS.len());
        let mut w = Window { ended: None, layer: Vec::new(), times: Vec::new(), bands: [[0; 2]; BANDS.len() + 1], began: None };
        let t0 = Instant::now();
        w.frame(t0, 5_000);
        w.frame(t0 + std::time::Duration::from_millis(21), 8_000);
        w.frame(t0 + std::time::Duration::from_millis(63), 20_000);
        assert_eq!(w.layer, [5_000, 8_000, 20_000]);
        assert_eq!(w.times.len(), 2, "the first frame has no time");
        assert_eq!(w.bands[1], [1, 8_000]);
        assert_eq!(w.bands[5], [1, 20_000]);
        let sorted = [1_000, 2_000, 3_000, 4_000];
        assert_eq!(at(&sorted, 0.0), 1.0);
        assert_eq!(at(&sorted, 1.0), 4.0);
        assert_eq!(at(&[], 0.5), 0.0);
    }
}
