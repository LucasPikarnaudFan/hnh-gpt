//! Opt-in `LARP_SUBMIT_AHEAD=1`: offloads the title's queue submissions and
//! subsequent queue `Signal`/`Wait` calls onto a dedicated layer thread
//! (`larp-submit-ahead`), preserving strict call order while letting the
//! title's `ExecuteCommandLists` return as soon as host-side command lists are
//! detached.
//!
//! Ported from LarpCity PR #5706 (`LARP_SUBMIT_AHEAD`, GPL-3.0-or-later) and
//! adapted to VODKA's queue (`VecDeque<Held>`, `WAITING_LEN` mirror,
//! `Releaser::Queue` pass accounting).
//!
//! What runs where:
//! - On the title's thread, at `ExecuteCommandLists`: what touches the title's
//!   lists (`crate::list::detach`, `detach_parts` from the first list cut at a
//!   memory-value wait, and frame-generation's note of an upscaler dispatch).
//!   The title may reset its lists immediately once the call returns: the
//!   detached host sides (`crate::list::Detached`: its `HostList`, upload
//!   memory and draw state) are owned by the queued call, exactly as with a
//!   submission a waiting queue holds (`Held::Run`, "the title may reset the
//!   list meanwhile").
//! - On `larp-submit-ahead`, in the order of the title's calls across all
//!   queues: submission preparation and host `ExecuteCommandLists`
//!   (`crate::queue::Ahead::run`), plus any queue `Signal` or `Wait` made while
//!   queued calls are still pending.
//!
//! HNH build (`LARP_HNH_DEUX_ETAGES=envoi`, P1 step 2): with lists written
//! down (`crate::list::thin`), the title's thread only closes them; the wait
//! for their translation moves here too, before the detach
//! ([`push_behind`], `crate::queue`'s `submit_behind`). Step 3
//! (`presentation`): the present is made here too, behind the frame's
//! submissions ([`push_present`]); the title's thread does not drain at its
//! present, it waits at the next one for this one to be made
//! ([`wait_present`]).
//!
//! Drain points ([`drain`]) where the title thread waits until every call
//! queued so far has executed: `PresentX`, final queue `Release`, blocking
//! `SetEventOnCompletion` with no event handle, and a null-queue
//! `ExecuteCommandLists`. (Upstream also drains on queue `Suspend`; this tree
//! has no queue suspend method, so there is no such drain point here.)
//! Fences still signal when their flights land after the worker submits them,
//! so title fence waits remain ordered.
//!
//! Lease lifetimes are thread-independent: [`keep_small`](crate::host)'s
//! `(lease, list)` holds and `Deferred::copies_held` travel with the
//! detached lists and are kept until the flight the worker's `execute_late`
//! starts lands, whichever thread started it. `cardzones::frame()` runs on
//! the title's present after the present drain, so no detached list can race
//! it.
//!
//! Disabled automatically when `LARP_GPU_TIMING` is enabled (no late flights).
//! Logs a periodic summary line alongside the frame line ([`line`]).

mod c21_file;
mod wake27;
mod c35_cpu;
pub(crate) mod c27_thin;
use std::cell::Cell;
use std::collections::VecDeque;
use std::sync::atomic::{AtomicU64, Ordering::Relaxed, Ordering::SeqCst};
use std::sync::{Condvar, Mutex, OnceLock};
use std::time::Instant;

/// Maximum queued calls before the title thread waits for room (counted).
const MOST_QUEUED: usize = 64;

/// Whether an opt-in switch value enables the feature (`1`, `on`, `true`).
fn opted_value(v: &str) -> bool {
    let v = v.trim();
    v == "1" || v.eq_ignore_ascii_case("on") || v.eq_ignore_ascii_case("true")
}

/// Whether `LARP_SUBMIT_AHEAD=1` is active (opt-in, default off).
pub(crate) fn on() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| {
        if !std::env::var("LARP_SUBMIT_AHEAD").is_ok_and(|v| opted_value(&v)) {
            return false;
        }
        if !crate::host::late() {
            tracing::warn!("submit ahead (LARP_SUBMIT_AHEAD): requires late submission, and LARP_GPU_TIMING is set; off");
            return false;
        }
        tracing::info!(
            "submit ahead (LARP_SUBMIT_AHEAD=1): title queue calls run in order on larp-submit-ahead; \
             ExecuteCommandLists returns once host lists are detached"
        );
        true
    })
}

/// A call queued for `larp-submit-ahead`.
enum Work {
    /// A detached title submission.
    Lists(crate::queue::Ahead),
    /// A queue `Signal` or `Wait`.
    Call(Box<dyn FnOnce() + Send>),
    Present(Box<dyn FnOnce() + Send>),
}

/// Pending calls in FIFO order, plus monotonic pushed/done counters.
struct Line {
    channels: wake27::Channels,
    wake: Wake193,
    queue: VecDeque<(Work, Instant)>,
    pushed: u64,
    done: u64,
}

// One consumer. All predicates and registrations live under LINE. The earliest
// requested ticket wakes *all* drainers. Later drainers recheck done and register
// again, so no additional lock/heap structure is needed for N concurrent waits.
#[derive(Default)]
struct Wake193 {
    target: Option<u64>,
    room: bool,
}
impl Wake193 {
    fn register(&mut self, ticket: u64) {
        self.target = Some(self.target.map_or(ticket, |t| t.min(ticket)));
    }

    fn reached(&mut self, done: u64, available: bool) -> bool {
        let due = self.target.is_some_and(|t| t <= done);
        if due { self.target = None; }
        let room = available && self.room;
        if room { self.room = false; }
        due || room
    }
}
fn fifo193() -> bool {
    static FAST: OnceLock<bool> = OnceLock::new();
    *FAST.get_or_init(|| std::env::var("HNH_GPT_193_FIFO").as_deref()==Ok("1"))
}

static LINE: Mutex<Line> = Mutex::new(Line { channels: wake27::Channels::new(), wake: Wake193 { target: None, room: false }, queue: VecDeque::new(), pushed: 0, done: 0 });
/// Signalled when work is pushed to [`LINE`].
static GIVEN: Condvar = Condvar::new();
/// Signalled when the worker completes work (wakes drains and full-queue waiters).
static RAN: Condvar = Condvar::new();
/// Lock-free mirror of [`Line::pushed`] and [`Line::done`] for [`busy`] (updated under [`LINE`]).
static PUSHED: AtomicU64 = AtomicU64::new(0);
static DONE: AtomicU64 = AtomicU64::new(0);

thread_local! {
    /// True on the `larp-submit-ahead` worker thread.
    static WORKER: Cell<bool> = const { Cell::new(false) };
}

fn lock() -> std::sync::MutexGuard<'static, Line> {
    LINE.lock().unwrap_or_else(|e| e.into_inner())
}

/// HNH build (`LARP_HNH_DEUX_ETAGES`, P1): whether this is `larp-submit-ahead`.
pub(crate) fn on_worker() -> bool {
    WORKER.get()
}

pub(crate) fn c23_frontier() -> u64 {
    if crate::c23_chain::enabled() { PUSHED.load(SeqCst) } else { 0 }
}

/// Whether any queued calls have not yet finished running. False when off.
pub(crate) fn busy() -> bool {
    on() && PUSHED.load(SeqCst) != DONE.load(SeqCst)
}

/// Reason the title thread drained the worker ([`drain`]).
#[derive(Clone, Copy)]
pub(crate) enum Drain {
    Present = 0,
    Fence = 1,
    Release = 2,
    Other = 3,
}

// Per-interval telemetry counters.
const CALLS: usize = 0;
const LISTS: usize = 1;
const OTHER: usize = 2;
const TAKE_US: usize = 3;
const RUN_US: usize = 4;
const DELAY_US: usize = 5;
const DELAY_MOST_US: usize = 6;
const QUEUED_MOST: usize = 7;
const FULL: usize = 8;
const FULL_US: usize = 9;
const RUNS: usize = 10;
/// Drains that waited, and their microseconds, by [`Drain`] (2 slots each).
const DRAINS: usize = 11;
/// Runs begun more than [`LATE_US`] after enqueue.
const LATE: usize = DRAINS + 8;
const PRESENT_US: usize = LATE + 1;
const NON_PRESENT_US: usize = LATE + 2;
const PRESENT_COUNT: usize = LATE + 3;
const N: usize = LATE + 4;

/// Threshold (8 ms, half a 60 FPS frame) past which a queued run is counted late ([`LATE`]).
const LATE_US: u64 = 8_000;

static STATS: [AtomicU64; N] = [const { AtomicU64::new(0) }; N];

fn add(i: usize, n: u64) {
    STATS[i].fetch_add(n, Relaxed);
}

/// HNH build (review of lot 2, B1): how `larp-submit-ahead` is made. With
/// `LARP_HNH_DEUX_ETAGES`'s `envoi` (and the steps on it) it finishes the
/// translation of the title's lists itself (`crate::list::thin`'s `finish`,
/// taking the recordings no thread of ours has begun), which may make a
/// pipeline there (`crate::pipeline`'s `make_here`: a shader translated,
/// then the pipeline made), and with `presentation` it compiles the
/// present's passes: it gets the stack of the threads that translate
/// (`crate::pipeline::worker_builder`: 8 MiB by default, or
/// `LARP_WORKER_STACK_MB`; VODKA's #481 and #905), not Rust's 2 MiB. A stack
/// overflow is no panic: [`worker`]'s `catch_unwind` would not catch it.
/// Without `envoi`, Rust's default, as in VODKA.
fn worker_thread() -> std::thread::Builder {
    let builder = if crate::deuxetages::envoi() { crate::pipeline::worker_builder() } else { std::thread::Builder::new() };
    builder.name("larp-submit-ahead".into())
}

/// Spawns `larp-submit-ahead` once; returns false if spawning failed (calls run inline).
fn started() -> bool {
    c21_file::prime();
    // Resolve the process-wide option outside LINE.
    let _ = wake27::mode();
    static STARTED: OnceLock<bool> = OnceLock::new();
    *STARTED.get_or_init(|| match worker_thread().spawn(worker) {
        Ok(_) => true,
        Err(e) => {
            tracing::warn!(error = %e, "submit ahead (LARP_SUBMIT_AHEAD): failed to spawn worker thread; running inline");
            false
        }
    })
}

/// Enqueues `work` in FIFO order behind previously queued calls: its place
/// in line (0: run at once, the worker thread could not be made).
fn push(work: Work) -> u64 {
    let _ = crate::c23_chain::now();
    if !started() {
        run(work);
        return 0;
    }
    let mut line = lock();
    if line.queue.len() >= MOST_QUEUED {
        // HNH build (`LARP_HNH_DEUX_ETAGES`, counts): the title's thread waits for room.
        let _full = crate::deuxetages::measure(crate::deuxetages::Kind::FullLine);
        let _noted = crate::stall::doing(crate::stall::Doing::SendsWait, line.pushed);
        let began = Instant::now();
        while line.queue.len() >= MOST_QUEUED {
            if fifo193() { line.wake.room = true; }
            if wake27::mode().track() { line.channels.ran = true; }
            line = RAN.wait(line).unwrap_or_else(|e| e.into_inner());
        }
        add(FULL, 1);
        add(FULL_US, began.elapsed().as_micros() as u64);
    }
    // If a ticket is in flight, its worker will pop the next one before parking.
    let wake = !fifo193() || line.done == line.pushed;
    let wake = if wake { line.channels.given(wake27::mode()) } else { false };
    let c23_at = Instant::now();
    line.queue.push_back((work, c23_at));
    line.pushed += 1;
    let place = line.pushed;
    PUSHED.store(line.pushed, SeqCst);
    STATS[QUEUED_MOST].fetch_max(line.queue.len() as u64, Relaxed);
    drop(line);
    if wake { GIVEN.notify_one(); }
    crate::c23_chain::queued(place, c23_at);
    place
}

/// Enqueues a detached title submission (taken starting at `began`).
pub(crate) fn push_lists(ahead: crate::queue::Ahead, began: Instant) {
    add(CALLS, 1);
    add(LISTS, ahead.lists() as u64);
    push(Work::Lists(ahead));
    add(TAKE_US, began.elapsed().as_micros() as u64);
}

/// HNH build (`LARP_HNH_DEUX_ETAGES=envoi`, P1 step 2): enqueues a title
/// submission of `lists` lists whose translation is waited for here, then
/// taken and run as [`push_lists`]' are (`crate::queue`'s `submit_behind`),
/// closed starting at `began`. Counted as a submission.
pub(crate) fn push_behind(lists: usize, run: impl FnOnce() + Send + 'static, began: Instant) {
    add(CALLS, 1);
    add(LISTS, lists as u64);
    push(Work::Call(Box::new(run)));
    add(TAKE_US, began.elapsed().as_micros() as u64);
}

/// HNH build (`LARP_HNH_DEUX_ETAGES=presentation`, P1 step 3): the place in
/// line of the last present queued ([`push_present`]); 0: none.
static LAST_PRESENT: AtomicU64 = AtomicU64::new(0);

/// HNH build (P1 step 3): enqueues the title's present behind the frame's
/// submissions (`crate::queue`'s `present_behind`). The title's thread does
/// not wait for it here, but at its next present ([`wait_present`]): at most
/// one present is in flight.
pub(crate) fn push_present(run: impl FnOnce() + Send + 'static) {
    let place = push(Work::Present(Box::new(run)));
    LAST_PRESENT.store(place, SeqCst);
}

/// HNH build (P1 step 3): waits until the present queued last has been
/// made (none, or made: at once; on the worker itself: never).
pub(crate) fn wait_present() {
    let place = LAST_PRESENT.load(SeqCst);
    if place == 0 || DONE.load(SeqCst) >= place || WORKER.get() {
        return;
    }
    let _before = crate::deuxetages::measure(crate::deuxetages::Kind::PresentBefore);
    let _noted = crate::stall::doing(crate::stall::Doing::SendsWait, place);
    let c21_start = crate::queue::c21_pacing::begin();
    c21_file::finish(lock(),place,4,None);
    crate::queue::c21_pacing::stall(c21_start);
}

/// Enqueues a queue `Signal` or `Wait` behind pending calls ([`busy`]).
pub(crate) fn push_call(call: impl FnOnce() + Send + 'static) {
    add(OTHER, 1);
    push(Work::Call(Box::new(call)));
}

/// Waits until every call enqueued before this point has run.
/// No-op on the worker thread itself or when the switch is off.
pub(crate) fn drain(why: Drain) {
    if !busy() || WORKER.get() {
        return;
    }
    wait_all(why);
}

fn wait_all(why: Drain) {
    // HNH build (`LARP_HNH_DEUX_ETAGES`, counts): the drains, by why.
    let _drain = crate::deuxetages::measure(match why {
        Drain::Present => crate::deuxetages::Kind::DrainPresent,
        _ => crate::deuxetages::Kind::DrainOther,
    });
    let began = Instant::now();
    let line = lock();
    let target = line.pushed;
    if line.done >= target {
        return;
    }
    let first_c27 = line.done.saturating_add(1);
    let noted = crate::stall::doing(crate::stall::Doing::SendsWait, target);
    c21_file::finish(line,target,why as u8,Some(began));
    drop(noted);
    add(DRAINS + 2 * why as usize, 1);
    add(DRAINS + 2 * why as usize + 1, began.elapsed().as_micros() as u64);
    if matches!(why, Drain::Present) && c27_thin::enabled() {
        let ended = Instant::now();
        drop(_drain);
        c27_thin::report(first_c27, target, began, ended);
    }
}

fn run(work: Work) {
    match work {
        Work::Lists(ahead) => ahead.run(),
        Work::Call(call) | Work::Present(call) => call(),
    }
}

/// Worker loop for `larp-submit-ahead`: executes queued calls in strict FIFO order.
fn worker() {
    WORKER.set(true);
    crate::deuxetages::worker();
    crate::host::frame_thread();
    // Match the title's submit thread priority so queued submissions are not delayed behind bulk workers.
    // SAFETY: GetCurrentThread returns a valid pseudo-handle for this thread.
    unsafe {
        use windows::Win32::System::Threading::*;
        let _ = SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_HIGHEST);
    }
    let streamlined = fifo193();
    let mode27 = wake27::mode();
    let direct27 = c21_file::direct_channel();
    let mut meter = c35_cpu::enabled().then(|| c35_cpu::METER.writer());
    if meter.is_some() {
        tracing::info!("hnh c35 cpu single-writer submit counters active");
    }
    let mut next = None;
    if streamlined {
        tracing::info!("hnh gpt193 single-consumer queue active, capacity={MOST_QUEUED}");
    }
    loop {
        let (work, at) = if let Some(item) = next.take() { item } else {
            let mut line = lock();
            while line.queue.is_empty() {
                if mode27.track() { line.channels.sleeping = true; }
                line = GIVEN.wait(line).unwrap_or_else(|e| e.into_inner());
                if mode27.track() { line.channels.sleeping = false; }
            }
            let Some((work, at)) = line.queue.pop_front() else { continue };
            (work, at)
        };
        let delay = at.elapsed().as_micros() as u64;
        let _delay_scope = crate::host::c26::enter(delay);
        let trace_c27 = c27_thin::enabled();
        let _c23_work = if crate::c23_chain::enabled() {
            crate::c23_chain::taking(DONE.load(SeqCst).saturating_add(1), at)
        } else { None };
        if trace_c27 { c27_thin::begin(DONE.load(SeqCst).saturating_add(1), delay); }
        if let Some(stats) = &mut meter {
            stats.begin(delay, delay > LATE_US);
        } else {
            add(RUNS, 1);
            add(DELAY_US, delay);
            STATS[DELAY_MOST_US].fetch_max(delay, Relaxed);
            if delay > LATE_US {
                add(LATE, 1);
            }
        }
        let presenting = matches!(&work, Work::Present(_));
        let began = Instant::now();
        let _c21_work = crate::cardzones::c21_submit::enabled().then(|| {
            crate::cardzones::c21_submit::enter(DONE.load(SeqCst).saturating_add(1), at, began)
        });
        let work = || crate::hnh_chemin::notre(crate::hnh_chemin::Notre::Envoie, || run(work));
        if std::panic::catch_unwind(std::panic::AssertUnwindSafe(work)).is_err() {
            // Mirror the title-thread FFI boundary where unwinding is impossible.
            tracing::error!("submit ahead (LARP_SUBMIT_AHEAD): a queued title call panicked on larp-submit-ahead; aborting");
            std::process::abort();
        }
        drop(_c21_work);
        let elapsed = began.elapsed().as_micros() as u64;
        if let Some(stats) = &mut meter {
            stats.elapsed(elapsed);
        } else {
            add(RUN_US, elapsed);
        }
        if trace_c27 { c27_thin::end(); }
        if let Some(stats) = &mut meter {
            stats.classify(elapsed, presenting);
        } else if presenting {
            add(PRESENT_US, elapsed);
            add(PRESENT_COUNT, 1);
        } else {
            add(NON_PRESENT_US, elapsed);
        }
        let c23_end;
        let (address, ran) = {
            let mut line = lock();
            line.done += 1;
            c21_file::completing(line.done);
            c23_end = crate::c23_chain::now();
            DONE.store(line.done, SeqCst);
            let notify = if streamlined {
                // Commit completion before taking the next item. Never run callbacks
                // with LINE held. Only pop one item to keep the backpressure bound.
                next = line.queue.pop_front();
                let done = line.done;
                let available = line.queue.len() < MOST_QUEUED;
                line.wake.reached(done, available)
            } else {
                true
            };
            line.channels.completion(mode27, notify, direct27)
        };
        if address { c21_file::notify(); }
        if ran { RAN.notify_all(); }
        crate::c23_chain::completed(c23_end);
    }
}

/// Logs per-frame `LARP_SUBMIT_AHEAD` telemetry alongside the periodic frame line.
pub(crate) fn line(frames: f64) {
    if !on() || frames <= 0.0 {
        return;
    }
    let mut s: [u64; N] = std::array::from_fn(|i| STATS[i].swap(0, Relaxed));
    if c35_cpu::enabled() {
        [s[RUNS], s[DELAY_US], s[DELAY_MOST_US], s[LATE], s[RUN_US],
            s[PRESENT_US], s[NON_PRESENT_US], s[PRESENT_COUNT]] = c35_cpu::METER.drain();
    }
    crate::host::c26::report();
    if wake27::mode().measure() {
        // No blocking lock and no logging while holding LINE.
        let report = LINE.try_lock().ok().map(|line| line.channels.stats);
        if let Some([given, given_idle, ran, ran_idle, address, address_idle]) = report {
            let filtering = wake27::mode().filter();
            tracing::info!(filtering, given, given_idle, ran, ran_idle, address, address_idle,
                "hnh c27 notification candidates cumulative");
        }
    }
    let per = |v: u64| v as f64 / frames;
    let ms = |us: u64| us as f64 / 1e3 / frames;
    // Independent atomic drains can straddle a worker completion. Record the
    // residual rather than treating a difference as a negative duration.
    tracing::info!("hnh gpt194 worker frames={frames:.0} presents={} present_us={} other_us={} total_us={} runs={}",
        s[PRESENT_COUNT],s[PRESENT_US],s[NON_PRESENT_US],s[RUN_US],s[RUNS]);
    let runs = s[RUNS].max(1);
    let drain = |d: Drain| (per(s[DRAINS + 2 * d as usize]), ms(s[DRAINS + 2 * d as usize + 1]));
    let (present, fence, release, other) =
        (drain(Drain::Present), drain(Drain::Fence), drain(Drain::Release), drain(Drain::Other));
    tracing::info!(
        "submit ahead (LARP_SUBMIT_AHEAD), a frame over {frames:.0} frames: {:.1} title submissions ({:.1} lists) \
         and {:.1} signals and waits behind them; on the title's threads {:.3} ms taking the lists, {:.3} ms waiting \
         at present ({:.1}), {:.3} at a fence ({:.1}), {:.3} at queue release ({:.1}), {:.3} elsewhere ({:.1}), \
         {:.3} for room in a full line ({:.1}); on larp-submit-ahead {:.3} ms running them, begun {:.3} ms after \
         enqueue on average and {:.3} at most, {} runs over 8 ms late; at most {} calls waiting",
        per(s[CALLS]),
        per(s[LISTS]),
        per(s[OTHER]),
        ms(s[TAKE_US]),
        present.1,
        present.0,
        fence.1,
        fence.0,
        release.1,
        release.0,
        other.1,
        other.0,
        ms(s[FULL_US]),
        per(s[FULL]),
        ms(s[RUN_US]),
        s[DELAY_US] as f64 / 1e3 / runs as f64,
        s[DELAY_MOST_US] as f64 / 1e3,
        s[LATE],
        s[QUEUED_MOST],
    );
}

#[cfg(test)]
mod tests {
    use super::{Drain, Work, opted_value, push, push_behind, push_present, wait_all, wait_present};
    use std::sync::{Arc, Mutex};

    #[test]
    fn gpt194_present_kind_preserves_execution() {
        use std::sync::atomic::{AtomicUsize, Ordering};
        let count = Arc::new(AtomicUsize::new(0));
        let c = Arc::clone(&count);
        let work = Work::Present(Box::new(move || { c.fetch_add(1, Ordering::SeqCst); }));
        assert!(matches!(&work, Work::Present(_)));
        super::run(work);
        assert_eq!(count.load(Ordering::SeqCst), 1);
    }

    #[test]
    fn fifo193_earliest_target_and_full_line_are_independent() {
        let mut wake = super::Wake193::default();
        for t in [40,22,57,31] { wake.register(t); }
        assert!(!wake.reached(21, true));
        wake.room = true;
        assert!(!wake.reached(21, false));
        assert!(wake.reached(21, true));
        assert!(!wake.reached(21, true));
        assert!(wake.reached(22, false));
        assert!(!wake.reached(23, true));
        wake.register(31);
        wake.room = true;
        assert!(wake.reached(31, true));
        assert!(!wake.reached(32, true));
    }

    #[test]
    fn fifo193_concurrent_producers_drains_and_present() {
        let _serial = serial();
        let log=Arc::new(Mutex::new(Vec::new()));
        let mut threads=Vec::new();
        for sender in 0..5 {
            let logs=log.clone();
            threads.push(std::thread::spawn(move || {
                for seq in 0..512 {
                    let records=logs.clone();
                    push(Work::Call(Box::new(move || {
                        if seq%113==0 {std::thread::yield_now();}
                        records.lock().unwrap().push((sender,seq));
                    })));
                    if seq%83==82 {wait_all(Drain::Other);}
                }
                wait_all(Drain::Present);
                assert_eq!(logs.lock().unwrap().iter().filter(|x| x.0==sender).count(),512);
            }));
        }
        for thread in threads {thread.join().unwrap();}
        push_present(|| {});
        wait_present();
        wait_all(Drain::Other);
        let all=log.lock().unwrap();
        assert_eq!(all.len(),2560);
        for sender in 0..5 {
            assert!(all.iter().filter(|x|x.0==sender).map(|p|p.1).eq(0..512));
        }
    }

    #[test]
    fn opt_in_parsing_accepts_expected_values() {
        assert!(opted_value("1"));
        assert!(opted_value(" 1 "));
        assert!(opted_value("on"));
        assert!(opted_value("ON"));
        assert!(opted_value("true"));
        assert!(!opted_value("0"));
        assert!(!opted_value("off"));
        assert!(!opted_value("false"));
        assert!(!opted_value(""));
        assert!(!opted_value("2"));
    }

    /// HNH build (review of lot 2, B1): with `envoi`, `larp-submit-ahead` is
    /// made with the stack of the threads that translate (8 MiB by default:
    /// it may translate lists and make pipelines there); without it, with
    /// Rust's default, as before. Each case in a child process, so that no
    /// other test sees the switches (each is read once), as VODKA's
    /// `offline_workers_use_the_requested_stack_without_a_device` does.
    #[cfg(windows)]
    #[test]
    fn the_worker_has_the_stack_of_the_threads_that_translate_with_envoi() {
        const CHILD: &str = "HNH_TEST_SUBMIT_AHEAD_STACK";
        let Ok(case) = std::env::var(CHILD) else {
            let test = std::thread::current();
            for (case, switch) in [("envoi", "envoi"), ("sans", "0")] {
                let output = std::process::Command::new(std::env::current_exe().unwrap())
                    .args(["--exact", test.name().unwrap()])
                    .env(CHILD, case)
                    .env("LARP_SUBMIT_AHEAD", "1")
                    .env("LARP_HNH_DEUX_ETAGES", switch)
                    .env_remove("LARP_GPU_TIMING")
                    .env_remove("LARP_WORKER_STACK_MB")
                    .env("RUST_MIN_STACK", "2097152")
                    .output()
                    .unwrap();
                let report = String::from_utf8_lossy(&output.stdout);
                assert!(output.status.success() && report.contains("1 passed"), "{case}: {report}");
            }
            return;
        };
        assert_eq!(crate::deuxetages::envoi(), case == "envoi");
        let (sent, reserved) = std::sync::mpsc::channel();
        push(Work::Call(Box::new(move || {
            #[link(name = "kernel32")]
            unsafe extern "system" {
                fn GetCurrentThreadStackLimits(low: *mut usize, high: *mut usize);
            }
            let (mut low, mut high) = (0, 0);
            // SAFETY: both output pointers refer to live, distinct pointer-sized integers.
            unsafe { GetCurrentThreadStackLimits(&mut low, &mut high) };
            sent.send(high - low).unwrap();
        })));
        let reserved = reserved.recv().unwrap();
        if case == "envoi" {
            assert!(reserved >= 8 << 20, "larp-submit-ahead reserves {reserved} bytes with envoi, under 8 MiB");
        } else {
            assert_eq!(reserved, 2 << 20, "larp-submit-ahead without envoi: Rust's default stack, as in VODKA");
        }
    }

    /// HNH build (P1): the tests that fill the worker's line, or hold the
    /// worker at a call until their own thread lets it go, run one at a
    /// time: with two at once, a test's thread could wait for room in a
    /// full line behind the call it has yet to let go.
    fn serial() -> std::sync::MutexGuard<'static, ()> {
        static SERIAL: Mutex<()> = Mutex::new(());
        SERIAL.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Calls run in strict FIFO order even past a full line, and `wait_all` waits for completion.
    #[test]
    fn calls_run_in_order_and_a_drain_waits_for_them() {
        let _serial = serial();
        let seen = Arc::new(Mutex::new(Vec::new()));
        for i in 0..200u32 {
            let seen = Arc::clone(&seen);
            push(Work::Call(Box::new(move || {
                if i % 50 == 0 {
                    std::thread::sleep(std::time::Duration::from_millis(2));
                }
                seen.lock().unwrap().push(i);
            })));
        }
        wait_all(Drain::Other);
        assert_eq!(*seen.lock().unwrap(), (0..200).collect::<Vec<_>>());
    }

    /// HNH build (`LARP_HNH_DEUX_ETAGES=envoi`): a submission whose
    /// translation is waited for here holds the calls queued behind it (a
    /// Signal, a Wait, the next submission) until it has run, and the
    /// present's drain waits for all of them.
    #[test]
    fn a_submission_behind_holds_the_calls_after_it() {
        let _serial = serial();
        let seen = Arc::new(Mutex::new(Vec::new()));
        let (translated, translation) = std::sync::mpsc::channel::<()>();
        {
            let seen = Arc::clone(&seen);
            push_behind(
                2,
                move || {
                    translation.recv().unwrap();
                    seen.lock().unwrap().push(0u32);
                },
                std::time::Instant::now(),
            );
        }
        for i in 1..=3u32 {
            let seen = Arc::clone(&seen);
            push(Work::Call(Box::new(move || seen.lock().unwrap().push(i))));
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
        assert!(seen.lock().unwrap().is_empty(), "nothing behind it runs before it");
        translated.send(()).unwrap();
        wait_all(Drain::Present);
        assert_eq!(*seen.lock().unwrap(), [0, 1, 2, 3]);
    }

    /// HNH build (`LARP_HNH_DEUX_ETAGES=presentation`): the present goes
    /// behind the frame's submissions; the title's next present waits for
    /// it to be made, and only for it (not for the next frame's calls).
    #[test]
    fn the_next_present_waits_for_the_one_before_only() {
        let _serial = serial();
        let seen = Arc::new(Mutex::new(Vec::new()));
        let (sent, sending) = std::sync::mpsc::channel::<()>();
        let (next_sent, next_sending) = std::sync::mpsc::channel::<()>();
        {
            let seen = Arc::clone(&seen);
            push(Work::Call(Box::new(move || {
                sending.recv().unwrap();
                seen.lock().unwrap().push("submission");
            })));
        }
        {
            let seen = Arc::clone(&seen);
            push_present(move || seen.lock().unwrap().push("present"));
        }
        {
            let seen = Arc::clone(&seen);
            push(Work::Call(Box::new(move || {
                next_sending.recv().unwrap();
                seen.lock().unwrap().push("next frame");
            })));
        }
        let waiting = std::thread::spawn(wait_present);
        std::thread::sleep(std::time::Duration::from_millis(5));
        assert!(!waiting.is_finished(), "the present is not made before the frame's submissions");
        sent.send(()).unwrap();
        waiting.join().unwrap();
        assert_eq!(*seen.lock().unwrap(), ["submission", "present"]);
        next_sent.send(()).unwrap();
        wait_all(Drain::Other);
        assert_eq!(*seen.lock().unwrap(), ["submission", "present", "next frame"]);
        // Made: the wait returns at once.
        wait_present();
    }

    /// HNH build (lot 2, `LARP_HNH_DEUX_ETAGES` with `LARP_HNH_FLIP`): the
    /// swap chain is never used from two threads at once. A change of it
    /// made on another thread (`ResizeBuffers`, a present: `crate::host`'s
    /// `Host::present` begins with [`wait_present`]) waits until the present
    /// in flight on `larp-submit-ahead` is made; that present, which may
    /// itself make the chain's buffers again for another size, does not wait
    /// for itself.
    #[test]
    fn a_swap_chain_change_elsewhere_waits_for_the_present_in_flight() {
        let _serial = serial();
        let seen = Arc::new(Mutex::new(Vec::new()));
        let (shown, showing) = std::sync::mpsc::channel::<()>();
        {
            let seen = Arc::clone(&seen);
            push_present(move || {
                // On the worker: what the present changes goes on at once.
                wait_present();
                seen.lock().unwrap().push("present begins");
                showing.recv().unwrap();
                seen.lock().unwrap().push("present made");
            });
        }
        let changing = {
            let seen = Arc::clone(&seen);
            std::thread::spawn(move || {
                wait_present();
                seen.lock().unwrap().push("change");
            })
        };
        std::thread::sleep(std::time::Duration::from_millis(5));
        assert!(!changing.is_finished(), "no change while the present is in flight");
        shown.send(()).unwrap();
        changing.join().unwrap();
        assert_eq!(*seen.lock().unwrap(), ["present begins", "present made", "change"]);
        // Made: a change goes on at once.
        wait_present();
    }
}
