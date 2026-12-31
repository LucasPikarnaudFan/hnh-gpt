//! Command queues. Submitted lists run on the host GPU and are waited for,
//! so fence signals complete at once.
#![allow(clippy::not_unsafe_ptr_arg_deref)]

pub(crate) mod c21_pacing;
mod c30_frame;
mod c30_split;
use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};

use crate::object::{self, E_INVALIDARG, HRESULT, Iid, Object, QUEUE, S_OK, Table, This, guid};
use crate::resource::PAGEABLE_IIDS;

const QUEUE_IIDS: [Iid; 4] = [
    guid(
        0x0ec870a6,
        0x5d7e,
        0x4c22,
        [0x8c, 0xfc, 0x5b, 0xaa, 0xe0, 0x76, 0x16, 0xed],
    ),
    PAGEABLE_IIDS[0],
    PAGEABLE_IIDS[1],
    PAGEABLE_IIDS[2],
];

#[repr(C)]
#[derive(Debug, Clone, Copy)]
pub(crate) struct QueueDesc {
    kind: u32,
    priority: i32,
    flags: u32,
    nodes: u32,
}

/// The title reads the list type right after the header.
#[repr(C)]
struct Queue {
    object: Object,
    kind: u32,
    desc: QueueDesc,
    /// What the queue was given after a wait for a fence that had not been
    /// reached, in order; it runs when the fence gets there.
    held: std::sync::Mutex<VecDeque<Held>>,
}
const _: () = assert!(std::mem::offset_of!(Queue, kind) == 0x10);

/// One thing a waiting queue holds back.
enum Held {
    /// The queue waits for the fence to reach the value.
    Wait(crate::fence::FenceRef, u64),
    /// A list of the next submission waits for a memory value.
    Value(crate::list::ValueWait),
    /// A submission: the lists' host sides, taken from the title's lists
    /// (which it may reset meanwhile), and the order they run in; and per
    /// host queue (`crate::queues`) the fence value from which the card has
    /// run what came before the bottom-of-pipe write that met a wait before
    /// it ([`value_met`]; 0: none).
    Run(Vec<crate::list::Detached>, Vec<usize>, [u64; 2]),
    /// A signal of the queue's, due after what it holds before it.
    Signal(crate::fence::FenceRef, u64),
}

/// The queues that hold something (their addresses). A queue is taken off
/// it and freed with this lock and [`RELEASING`] held ([`release`]): who
/// reads a queue through it holds one of the two.
static WAITING: std::sync::Mutex<Vec<usize>> = std::sync::Mutex::new(Vec::new());
/// Lock-free mirror of `WAITING.len()` so `release_held()` skips the mutex
/// completely when no queue is waiting.
static WAITING_LEN: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

// A second queue could mask a missing first-wait registration in these tests.
#[cfg(test)]
pub(crate) static QUEUE_TEST: std::sync::Mutex<()> = std::sync::Mutex::new(());

/// One pass of [`release_held`] at a time. A queue's own submissions keep
/// their order without it: a pass holds the queue's `held` lock from
/// taking a submission off its front until the submission is sent, so a
/// second pass cannot send the one behind it first. What it orders is the
/// pass's last word, [`STANDS_AT_VALUE`]: each pass says whether a queue
/// is left standing at an unmet memory value, and with two passes at once
/// an older pass's "no" could land after a newer pass's "yes", and the
/// watcher ([`watch_values`]) would sleep while a queue stands at the gate.
/// It is held for the whole pass, waits for the card included, and is not
/// narrowed: every wait for the card inside a pass is also under the host's
/// submission lock (a submission sent or waited for, a settle for a value
/// wait), which any caller that could send work needs as well, so a
/// narrower lock would free no one to send. It also keeps a queue from
/// being freed while a pass reads it from its copy of [`WAITING`]
/// ([`release`]).
static RELEASING: std::sync::Mutex<()> = std::sync::Mutex::new(());

/// Who waits to take [`RELEASING`] ([`RELEASE_WAITED`]'s places).
#[derive(Clone, Copy)]
pub(crate) enum Releaser {
    /// The title's queue calls: a submission, a wait, the release of a
    /// queue.
    Queue = 0,
    /// The title's present.
    Present = 1,
    /// A fence set at once by a signal (`crate::fence`): the title's
    /// signal on the fence, or a queue's that nothing holds back.
    Fence = 2,
    /// The thread that looks at the queues after a landing
    /// (`crate::host`).
    Helper = 3,
    /// The thread that watches the memory value a queue stands at
    /// ([`watch_values`]).
    Watcher = 4,
}

/// Since the last frame-rate line: microseconds spent waiting to take
/// [`RELEASING`], by [`Releaser`].
static RELEASE_WAITED: [AtomicU64; 5] = [const { AtomicU64::new(0) }; 5];

/// [`RELEASING`], taken for `by`, its wait counted.
fn releasing(by: Releaser) -> std::sync::MutexGuard<'static, ()> {
    let waiting = std::time::Instant::now();
    let one = lock(&RELEASING);
    RELEASE_WAITED[by as usize].fetch_add(waiting.elapsed().as_micros() as u64, Ordering::Relaxed);
    one
}

/// For the frame-rate line: [`RELEASE_WAITED`] since the last one, and
/// zeroed.
pub(crate) fn release_waited() -> [u64; 5] {
    RELEASE_WAITED.each_ref().map(|w| w.swap(0, Ordering::Relaxed))
}

/// Whether a queue stands at a wait for a memory value that is not met
/// ([`release_held`] says so each time it has looked), and the word for the
/// thread that watches such memory ([`watch_values`]).
static STANDS_AT_VALUE: (std::sync::Mutex<bool>, std::sync::Condvar) =
    (std::sync::Mutex::new(false), std::sync::Condvar::new());

/// How often the memory of a value wait a queue stands at is read.
const VALUE_WATCH: std::time::Duration = std::time::Duration::from_micros(100);

/// The thread that reads the memory value a queue stands at, while one
/// does, and has the queues looked at once it is met.
///
/// A queue's wait for a memory value is the card's on the console: the
/// card goes on when the value is there, whoever stored it. The title
/// stores one such value with its CPU, with no call of ours behind the
/// store: its CPU gate word, by a job that nothing on its CPU waits for.
/// Everything else that
/// looks at the queues is a call of the title's or a landing of ours
/// ([`release_held`]'s callers), and the title need not make one: its
/// render thread, in a synchronous texture read-back, submits and then
/// spins on its fence's memory, the signal of which the queue holds behind
/// the gate's wait. With the store after the last look, no frame followed
/// (five runs, the first frame of the world at a cap of
/// 60).
fn watch_values() {
    crate::host::frame_thread();
    loop {
        {
            let mut stands = lock(&STANDS_AT_VALUE.0);
            while !*stands {
                let _noted = crate::stall::doing(crate::stall::Doing::Idle, 0);
                stands = STANDS_AT_VALUE.1.wait(stands).unwrap_or_else(|e| e.into_inner());
            }
        }
        std::thread::sleep(VALUE_WATCH);
        // Without a wait for a lock a looker holds: it looks itself.
        let met = WAITING.try_lock().is_ok_and(|waiting| {
            waiting.iter().any(|&q| {
                // SAFETY: a live queue: one is freed and taken off the list with the list locked ([`release`]).
                let held = unsafe { &(*(q as *const Queue)).held };
                held.try_lock().is_ok_and(|held| matches!(held.front(), Some(Held::Value(wait)) if wait.met()))
            })
        });
        if met {
            static SEEN: AtomicU64 = AtomicU64::new(0);
            let seen = SEEN.fetch_add(1, Ordering::Relaxed) + 1;
            if seen <= 4 || seen.is_power_of_two() {
                tracing::debug!(
                    times = seen,
                    "queues: a memory value a queue stood at was stored with no call behind it; the queues are looked at"
                );
            }
            release_held(false, Releaser::Watcher);
        }
    }
}

/// Says whether a queue stands at an unmet wait for a memory value
/// ([`STANDS_AT_VALUE`]), and starts the thread that watches for it.
fn stands_at_value(stands: bool) {
    let mut now = lock(&STANDS_AT_VALUE.0);
    if *now == stands {
        return;
    }
    *now = stands;
    drop(now);
    if stands {
        static WATCHER: std::sync::Once = std::sync::Once::new();
        WATCHER.call_once(|| {
            if let Err(e) = std::thread::Builder::new().name("larp-value-wait".into()).spawn(watch_values) {
                tracing::warn!(error = %e, "queues: no thread to watch the memory values they wait for");
            }
        });
        STANDS_AT_VALUE.1.notify_one();
    }
}

fn lock<T>(mutex: &std::sync::Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(|e| e.into_inner())
}

// Queues wait for fences, and a list is cut into host lists at its waits
// for memory values (`crate::list::cut`): a queue runs a submission part by
// part ([`submit_cut`]), standing at each wait until the value is in
// memory, with everything recorded before the wait run and its
// bottom-of-pipe writes done, as on the console.
//
// Holding a submission whole made the title's queues wait for each other:
// a graphics submission was held for a value a compute list writes, and
// that compute list for a value an earlier list of the same graphics
// submission writes. Nothing moved until the present forced it, and the
// title reached its present only after waiting about 2.5 s, every frame
// (four runs: 2.4-2.9 s from the last submission to the present call,
// 13-32 ms before waits were honoured; the frame's main graphics
// submissions, 88 lists, ran forced, the compute lists before them).
// Held list by list a wait still held its whole list: the title's lists
// are chains of jobs, each behind a wait for a value another queue's list
// writes in the middle of its own chain (one frame: a compute
// list of 433 commands with 13 waits; graphics lists of the form "341
// dispatches, wait, draws"), so two lists each waited for a write behind
// the other's wait and only the present moved them, in the wrong order.
//
// A present runs what queues still hold: a wait is not kept across frames.

/// A submission to a queue whose lists are cut at their waits.
/// The lists before the first one that waits run at once if the queue
/// holds nothing; the rest goes behind what the queue holds, part by part
/// (`crate::list::detach_parts`): the waits of a part, then its host
/// lists. [`release_held`] runs the queue's line as far as the values are
/// there, now and whenever a submission has run.
fn submit_cut(this: This, lists: &[This]) {
    let Some(host) = crate::host::host() else {
        return;
    };
    // `LARP_SUBMIT_AHEAD`: detach host lists on the title thread and prepare/submit on the layer thread.
    if crate::submitahead::on() {
        // HNH build (`LARP_HNH_DEUX_ETAGES=presentation`): a detach on the
        // title's thread comes after the present in flight, as it came after
        // the present's drain (`crate::cardzones::frame` runs in it).
        if crate::deuxetages::presentation()
            || crate::hnh_essais::prevu(crate::hnh_essais::Essai::Presente)
            || crate::hnh_generation::prevue()
        {
            crate::submitahead::wait_present();
        }
        let began = std::time::Instant::now();
        // HNH build (chantier 7, `LARP_HNH_FG_DEUX_ETAGES`): the inputs the
        // lists name are taken here and become the last submitted on
        // `larp-submit-ahead`, in line with a present made there.
        let in_line = (crate::deuxetages::presentation() && crate::dlssfg::fg_deux_etages())
            || crate::hnh_generation::prevue();
        let mut resolved = None;
        let ahead = {
            // HNH build (`LARP_HNH_DEUX_ETAGES`, counts): taking the host lists on the title's thread.
            let _take = crate::deuxetages::measure(crate::deuxetages::Kind::Take);
            let ahead = Ahead::take(this, lists);
            if in_line {
                resolved = crate::dlssfg::resolve_submitted(lists);
            } else {
                crate::dlssfg::submitted(lists);
            }
            ahead
        };
        crate::submitahead::push_lists(ahead, began);
        if let Some(resolved) = resolved {
            crate::submitahead::push_call(move || crate::dlssfg::store_submitted(resolved));
        }
        return;
    }
    let held = lock(&queue(this).held);
    let first = if held.is_empty() {
        lists
            .iter()
            .position(|&l| crate::list::cut_list(l))
            .unwrap_or(lists.len())
    } else {
        0
    };
    #[cfg(feature = "diagnostics")]
    crate::capture::op(this as usize, || {
        let named: Vec<String> = lists
            .iter()
            .map(|&l| match crate::list::host_list(l) {
                Some(h) => format!("{:#x}", std::ptr::from_ref(h) as usize),
                None => format!("title {l:?}"),
            })
            .collect();
        format!(
            "SUBMIT queue kind {:?} held {} lists {named:?} (the first {first} run at once, the rest part by part)",
            Some(queue(this).kind),
            first < lists.len()
        )
    });
    let late = first > 0 && crate::host::late();
    // HNH build (`LARP_HNH_DEUX_ETAGES`, counts): the preparation on the calling thread.
    let prepare = crate::deuxetages::measure(crate::deuxetages::Kind::Prepare);
    // A concurrent signal or wait on this title queue goes after every
    // group of the immediate submission.
    let sent = late && crate::host::sendprep::execute(host, &lists[..first], crate::queues::for_kind(queue(this).kind));
    drop(held);
    if late && !sent {
        // Sent to the card and not waited for: their host sides are taken
        // from the title's lists (which it may reset before they have run)
        // and come back, with their tables' slots, when they are settled.
        let (taken, order) = crate::list::detach(&lists[..first]);
        host.execute_late(taken, order, crate::queues::for_kind(queue(this).kind), [0; 2]);
    } else if first > 0 && !late {
        let now: Vec<_> = lists[..first]
            .iter()
            .flat_map(|&l| crate::list::host_lists_of(l))
            .collect();
        host.execute(&now);
        // They have run: their descriptor tables' slots are free again, as
        // on the path without cuts ([`execute`]). This path replaced that
        // one without the call, so the lists that run at once kept their
        // slots until the title's reset and the ring ran out as before
        // (one run: 3,143 of 15,942 tables refused in one frame).
        crate::list::tables_done(&lists[..first]);
    }
    drop(prepare);
    // An upscaler dispatch among them is the one the next present's frame
    // generation goes by, whether its list runs now or is held at a wait:
    // the present runs what the queues still hold before it shows anything.
    crate::dlssfg::submitted(lists);
    if first < lists.len() {
        let parts = crate::list::detach_parts(&lists[first..]);
        static SEEN: AtomicU64 = AtomicU64::new(0);
        if SEEN.fetch_add(1, Ordering::Relaxed) < 8 {
            tracing::debug!(
                kind = queue(this).kind,
                lists = lists.len(),
                run_at_once = first,
                parts = parts.len(),
                waits = parts.iter().map(|p| p.0.len()).sum::<usize>(),
                "queues: a submission is given to its queue part by part (its lists wait for memory values)"
            );
        }
        {
            let mut held = lock(&queue(this).held);
            for (waits, taken, order) in parts {
                held.extend(waits.into_iter().map(Held::Value));
                held.push_back(Held::Run(taken, order, [0; 2]));
            }
        }
        mark_waiting(this);
    }
    // What ran may be what another queue waits for, and what was just
    // given to the queue may be free to run already.
    release_held(false, Releaser::Queue);
}

/// `LARP_SUBMIT_AHEAD` (`crate::submitahead`): detached title submission sent on the layer thread.
/// Ported from LarpCity PR #5706 (GPL-3.0-or-later), adapted to VODKA's
/// queue (`VecDeque<Held>` with the `WAITING_LEN` mirror).
pub(crate) struct Ahead {
    queue: usize,
    to: usize,
    head: Vec<(Vec<crate::list::Detached>, Vec<usize>)>,
    tail: crate::list::Parts,
    lists: usize,
    /// HNH build, `LARP_HNH_ENVOI_COUPE` (`crate::host::sendprep::ahead_take`): what the layer thread needs to
    /// cut the head when it runs at once. None (the switch off, a small head): the head goes whole, as before.
    cut: Option<crate::host::sendprep::AheadCut>,
}

// SAFETY: detached host command lists are Send, and the queue stays live until `release`,
// which drains `submitahead` first.
unsafe impl Send for Ahead {}

impl Ahead {
    fn take(this: This, lists: &[This]) -> Ahead {
        let cut = lists.iter().position(|&l| crate::list::cut_list(l)).unwrap_or(lists.len());
        // Before the head is detached: it reads the title's lists (HNH build, `LARP_HNH_ENVOI_COUPE`).
        let split = crate::host::sendprep::ahead_take(&lists[..cut]);
        let head = if cut > 0 { vec![crate::list::detach(&lists[..cut])] } else { Vec::new() };
        let tail = if cut < lists.len() { crate::list::detach_parts(&lists[cut..]) } else { Vec::new() };
        Ahead {
            queue: this as usize,
            to: crate::queues::for_kind(queue(this).kind),
            head,
            tail,
            lists: lists.len(),
            cut: split,
        }
    }

    pub(crate) fn lists(&self) -> usize {
        self.lists
    }

    pub(crate) fn run(self) {
        let this = self.queue as This;
        let Some(host) = crate::host::host() else {
            return;
        };
        let (now, behind) = if lock(&queue(this).held).is_empty() {
            (self.head, Vec::new())
        } else {
            (Vec::new(), self.head)
        };
        // Held behind the queue's line, the head stays whole (HNH build: its cut is only for a head that runs now).
        let mut cut = self.cut;
        for (taken, order) in now {
            match cut.take() {
                Some(cut) => crate::host::sendprep::execute_ahead(host, taken, order, self.to, cut),
                None => host.execute_late(taken, order, self.to, [0; 2]),
            }
        }
        let mut pushed = false;
        {
            let mut held = lock(&queue(this).held);
            for (taken, order) in behind {
                held.push_back(Held::Run(taken, order, [0; 2]));
                pushed = true;
            }
            for (waits, taken, order) in self.tail {
                held.extend(waits.into_iter().map(Held::Value));
                held.push_back(Held::Run(taken, order, [0; 2]));
                pushed = true;
            }
        }
        if pushed {
            mark_waiting(this);
        }
        release_held(false, Releaser::Queue);
    }
}

/// HNH build (`LARP_HNH_DEUX_ETAGES=envoi`, P1 step 2, with
/// `LARP_SUBMIT_AHEAD`): a submission of lists all written down
/// (`crate::list::thin`) returns once they are closed and marked submitted.
/// `larp-submit-ahead` waits for their translation in the title's order of
/// calls, then takes their host sides and runs them as [`Ahead`] does (what
/// [`submit_cut`] did on the title's thread). The title may reset its lists
/// at once: each recording keeps the list of ours it is translated into
/// until that is taken. A call queued after it (a Signal, a Wait, another
/// submission) runs after it, as any call behind a submission sent ahead
/// (`crate::submitahead`); the drains (present, fence wait, release) wait
/// for it.
fn submit_behind(this: This, lists: &[This]) {
    let began = std::time::Instant::now();
    let closed = crate::list::thin_close(lists);
    let queue = this as usize;
    crate::submitahead::push_behind(lists.len(), move || run_behind(queue as This, closed), began);
}

/// [`submit_behind`]'s second half, on `larp-submit-ahead`.
fn run_behind(this: This, closed: crate::list::ThinClosed) {
    // HNH (`LARP_HNH_TETE_EN_AVANCE`): the first `gone` of them went to the card while the rest was translated.
    let (lists, kept, gone) = if crate::host::hnh_tete::allume() {
        crate::list::thin_finish_en_avance(closed, &mut |avance| en_avance(this, avance))
    } else {
        let (lists, kept) = crate::list::thin_finish(closed);
        (lists, kept, 0)
    };
    if gone > 0 && lists[gone..].iter().any(|&l| crate::list::has_setup_sync(l)) {
        crate::host::hnh_tete::suite_tenue();
    }
    #[cfg(feature = "diagnostics")]
    crate::passes::submitted(
        this as usize,
        queue(this).kind,
        lists.iter().flat_map(|&l| crate::list::host_parts(l)),
    );
    let ahead = {
        let _take = crate::deuxetages::measure(crate::deuxetages::Kind::Take);
        let ahead = Ahead::take(this, &lists[gone..]);
        crate::dlssfg::submitted(&lists);
        ahead
    };
    // The host sides are taken: the recordings may go (and the lists of ours
    // with them, to be used again).
    drop(kept);
    ahead.run();
}

/// HNH (`LARP_HNH_TETE_EN_AVANCE`, [`crate::host::hnh_tete`]): the first lists of a submission of the title's on
/// queue `this`, translated, go to the card now, as [`Ahead::run`] sends a head; the rest follows, from
/// [`run_behind`], as a submission of its own. What other queues hold for it is released behind the rest, as before.
/// With `LARP_HNH_MORCEAUX`, so does what is translated of the list after them.
pub(crate) fn en_avance(this: This, avance: crate::host::hnh_tete::Avance<'_>) -> Result<(), crate::host::hnh_tete::Refus> {
    use crate::host::hnh_tete::{self, Avance, Refus};
    let to = crate::queues::for_kind(queue(this).kind);
    let host = || crate::host::host().ok_or(Refus::Carte);
    // (Only this thread adds to an empty line, further on: a Signal or a Wait of the title's goes behind this call.)
    let tenue = |lists: &[This]| {
        !lock(&queue(this).held).is_empty() || lists.iter().any(|&l| crate::list::cut_list(l))
    };
    let (lists, morceaux) = match avance {
        Avance::Tete(lists) | Avance::Demande(lists) if tenue(lists) => return Err(Refus::Retenue),
        Avance::Tete(lists) => {
            hnh_tete::merite(host()?, lists, to)?;
            (lists, Vec::new())
        }
        Avance::Demande(lists) => return hnh_tete::libre(host()?, lists, to),
        Avance::Morceaux(lists, morceaux) => (lists, morceaux),
    };
    let host = host()?;
    let began = std::time::Instant::now();
    let combien = morceaux.len();
    let (mut taken, mut order) = {
        let _take = crate::deuxetages::measure(crate::deuxetages::Kind::Take);
        crate::list::detach(lists)
    };
    order.extend(taken.len()..taken.len() + combien);
    taken.extend(morceaux);
    {
        let _prepare = crate::deuxetages::measure(crate::deuxetages::Kind::Prepare);
        host.execute_late(taken, order, to, [0; 2]);
    }
    if combien == 0 {
        hnh_tete::partie(lists.len(), began.elapsed());
    } else {
        hnh_tete::morceau_parti(combien, began.elapsed());
    }
    Ok(())
}

/// Keep the fast path in `release_held` in sync with every source of waits,
/// including a queue waiting on its first fence (vodka-rdna 66a9a94).
fn mark_waiting(this: This) {
    let mut waiting = lock(&WAITING);
    if !waiting.contains(&(this as usize)) {
        waiting.push(this as usize);
        WAITING_LEN.store(waiting.len(), Ordering::Release);
    }
}

/// Adds `what()` to what the queue holds, if it holds anything (it waits
/// for a fence): whether it was added.
fn hold(this: This, what: impl FnOnce() -> Held) -> bool {
    if this.is_null() {
        return false;
    }
    let mut held = lock(&queue(this).held);
    if held.is_empty() {
        return false;
    }
    held.push_back(what());
    true
}

/// Runs what waiting queues hold as far as their fences have been reached
/// (`all`: all of it), each queue's in the order it was given. Called
/// where a fence may have moved: after a signal and after a submission (a
/// list's bottom-of-pipe write may be into a fence), never from inside
/// one. `by` says who calls, for the count of waits to take
/// [`RELEASING`].
pub(crate) fn release_held(all: bool, by: Releaser) {
    if WAITING_LEN.load(Ordering::Acquire) == 0 {
        return;
    }
    if lock(&WAITING).is_empty() {
        return;
    }
    // HNH build (`LARP_HNH_DEUX_ETAGES`, counts): held runs on a title's thread or larp-submit-ahead.
    let _held = crate::deuxetages::measure(crate::deuxetages::Kind::Held);
    let _zones = crate::submitzones::enter(crate::submitzones::Place::Release);
    // `LARP_OPT_RELEASE_HELD`: passes that do not wait for another.
    if crate::renderopt::release_held() {
        release_held_flagged(all, by);
        return;
    }
    let _one = releasing(by);
    drain_held(all);
}

/// `LARP_OPT_RELEASE_HELD` (ported from the newer source tree): set by a
/// pass that found [`RELEASING`] held and left; the holder, having let the
/// lock go, finds it and runs one more pass (not forced).
///
/// Nothing is lost: the flag is set (sequentially consistent) before the
/// failed try-lock, so the holder that made it fail lets the lock go after
/// the set, and every holder reads the flag after letting the lock go; a
/// holder clears it only right before a pass, which then sees what the
/// flag was set for. A holder that finds the flag but cannot take the lock
/// again leaves it to the thread that has the lock, which reads the flag
/// in its turn. Every holder of [`RELEASING`] does so ([`release`] too).
static RECHECK: AtomicBool = AtomicBool::new(false);

/// [`release_held`] with `LARP_OPT_RELEASE_HELD`: a title queue call, the
/// helper and the value watcher, not forcing, leave at a held lock (the
/// flag set); a fence signal and the present wait for it as before.
fn release_held_flagged(all: bool, by: Releaser) {
    let speculative = !all && matches!(by, Releaser::Queue | Releaser::Helper | Releaser::Watcher);
    let mut one = if speculative {
        RECHECK.store(true, Ordering::SeqCst);
        match RELEASING.try_lock() {
            Ok(g) => g,
            Err(std::sync::TryLockError::Poisoned(e)) => e.into_inner(),
            Err(std::sync::TryLockError::WouldBlock) => {
                return;
            }
        }
    } else {
        releasing(by)
    };
    let mut all = all;
    loop {
        RECHECK.store(false, Ordering::SeqCst);
        drain_held(all);
        drop(one);
        if !RECHECK.load(Ordering::SeqCst) {
            break;
        }
        // A rerun never forces: what was left for it is a speculative pass.
        all = false;
        one = match RELEASING.try_lock() {
            Ok(g) => g,
            Err(std::sync::TryLockError::Poisoned(e)) => e.into_inner(),
            Err(std::sync::TryLockError::WouldBlock) => {
                break;
            }
        };
    }
}

/// One pass over the waiting queues, [`RELEASING`] held by the caller.
fn drain_held(all: bool) {
    // Whether a queue is left standing at a memory value: the last pass
    // over the queues says (it moves nothing).
    let mut at_value;
    loop {
        at_value = false;
        let queues = lock(&WAITING).clone();
        let mut moved = false;
        for q in queues {
            // SAFETY: a live queue: one is freed and taken off the list
            // only with `RELEASING` held, which this pass holds
            // ([`release`]).
            let held = unsafe { &(*(q as *const Queue)).held };
            let mut held = lock(held);
            loop {
                let met = match held.front() {
                    None => break,
                    Some(Held::Wait(fence, value))
                        if !all && crate::fence::value(fence.as_this()) < *value =>
                    {
                        break;
                    }
                    Some(Held::Value(wait)) => match value_met(wait) {
                        None if !all => {
                            at_value = true;
                            break;
                        }
                        met => met,
                    },
                    Some(_) => None,
                };
                match held.pop_front().expect("the queue holds the entry just checked") {
                    Held::Wait(..) => {}
                    Held::Value(wait) => {
                        // The part behind the wait goes behind the write
                        // that meets it, on whichever host queue.
                        if let Some(after) = met
                            && let Some(Held::Run(_, _, behind)) = held.iter_mut().find(|h| matches!(h, Held::Run(..)))
                        {
                            for (b, a) in behind.iter_mut().zip(after) {
                                *b = (*b).max(a);
                            }
                        }
                        // Passed at a present without being met: what the
                        // queue stood at.
                        if all && met.is_none() {
                            static SEEN: AtomicU64 = AtomicU64::new(0);
                            if SEEN.fetch_add(1, Ordering::Relaxed) < 16 {
                                tracing::warn!(
                                    queue = format_args!("{q:#x}"),
                                    ?wait,
                                    "queues: a wait for a memory value was not met at a present; the queue runs on"
                                );
                            }
                        }
                    }
                    Held::Run(lists, order, after) => {
                        // Diagnostics: the fed heap's check names the
                        // lists a released part (`crate::heapfeed::Released`).
                        #[cfg(feature = "diagnostics")]
                        let _released = crate::heapfeed::Released::part();
                        #[cfg(feature = "diagnostics")]
                        crate::capture::op(q, || {
                            format!(
                                "RUN held submission of {} lists (forced {all})",
                                order.len()
                            )
                        });
                        // Diagnostics: the part behind this one stands at
                        // waits that are met already, so the two could have
                        // been one host submission (one wait for the card,
                        // each range shaders write compared once).
                        #[cfg(feature = "diagnostics")]
                        {
                            let waits = held.iter().take_while(|h| matches!(h, Held::Value(_))).count();
                            if waits > 0
                                && matches!(held.get(waits), Some(Held::Run(..)))
                                && held.iter().take(waits).all(|h| matches!(h, Held::Value(w) if w.met()))
                            {
                                crate::copystat::add(crate::copystat::C::PartsTogether, 1);
                            }
                        }
                        if crate::host::late()
                            && let Some(host) = crate::host::host()
                        {
                            // Not waited for: the host keeps the lists
                            // until they are settled.
                            // SAFETY: a live queue, as above.
                            let kind = unsafe { (*(q as *const Queue)).kind };
                            host.execute_late(lists, order, crate::queues::for_kind(kind), after);
                        } else {
                            let _ = after;
                            let ran = {
                                let runs: Vec<&crate::host::HostList> =
                                    order.iter().map(|&i| lists[i].host()).collect();
                                match crate::host::host() {
                                    Some(host) => {
                                        host.execute(&runs);
                                        true
                                    }
                                    None => false,
                                }
                            };
                            // They have run: their host lists are used again.
                            if ran {
                                crate::list::recycle(lists, &order);
                            }
                        }
                        if all {
                            #[cfg(feature = "diagnostics")]
                            crate::copystat::add(crate::copystat::C::Forced, 1);
                            static ONCE: AtomicBool = AtomicBool::new(false);
                            if !ONCE.swap(true, Ordering::Relaxed) {
                                tracing::warn!(
                                    "queues: a queue still held a submission at a present; its fence was not reached"
                                );
                            }
                        }
                    }
                    // Behind what was sent to the card and not waited
                    // for, if anything was.
                    Held::Signal(fence, value) => {
                        if !crate::host::late_signal(fence.addr(), value) {
                            crate::fence::set(fence.as_this(), value);
                        }
                    }
                }
                moved = true;
            }
            if held.is_empty() {
                let mut waiting = lock(&WAITING);
                waiting.retain(|&w| w != q);
                WAITING_LEN.store(waiting.len(), Ordering::Release);
            }
        }
        if !moved {
            break;
        }
    }
    stands_at_value(at_value);
}

/// What each waiting queue holds, for the stall report (`crate::stall`):
/// its kind, what it stands at with the value there now, and what is
/// behind that. A title thread that waits for a fence a queue holds a
/// signal of, before the present that would run the queue on, waits for
/// good (the title's synchronous texture read-back does, in three runs).
/// Looks without waiting: a lock found held is said.
pub(crate) fn held_report() -> Vec<String> {
    let Ok(waiting) = WAITING.try_lock() else {
        return vec!["queues: the list of waiting queues is locked".into()];
    };
    let mut lines = Vec::new();
    for &q in waiting.iter() {
        // SAFETY: a live queue: one is freed and taken off the list with the list locked ([`release`]).
        let queue = unsafe { &*(q as *const Queue) };
        let Ok(held) = queue.held.try_lock() else {
            lines.push(format!("queue {q:#x} kind {}: what it holds is locked", queue.kind));
            continue;
        };
        let stands = match held.front() {
            None => "nothing".to_string(),
            Some(Held::Wait(fence, value)) => {
                format!("a wait for the fence {:#x} to reach {value} (now {})", fence.addr(), crate::fence::value(fence.as_this()))
            }
            Some(Held::Value(wait)) => format!("{wait:?} (in memory now: {:?})", wait.now()),
            Some(Held::Run(_, order, _)) => format!("a submission of {} lists", order.len()),
            Some(Held::Signal(fence, value)) => format!("a signal of the fence {:#x} to {value}", fence.addr()),
        };
        let count = |f: fn(&Held) -> bool| held.iter().filter(|h| f(h)).count();
        let signals: Vec<String> = held
            .iter()
            .filter_map(|h| match h {
                Held::Signal(fence, value) => {
                    Some(format!("{:#x} to {value} (now {})", fence.addr(), crate::fence::value(fence.as_this())))
                }
                _ => None,
            })
            .take(4)
            .collect();
        lines.push(format!(
            "queue {q:#x} kind {} stands at {stands}; behind it {} fence waits, {} value waits, {} submissions, {} signals {signals:?}",
            queue.kind,
            count(|h| matches!(h, Held::Wait(..))),
            count(|h| matches!(h, Held::Value(_))),
            count(|h| matches!(h, Held::Run(..))),
            count(|h| matches!(h, Held::Signal(..))),
        ));
    }
    lines
}

/// Whether a queue may pass `wait`: memory holds the value, or, with
/// submissions sent to the card without a wait (`crate::host::late`), it
/// will once those in the air have run. If it may, per host queue the
/// fence value from which the card has run what came before the
/// bottom-of-pipe write that meets it (0: none), which the part behind the
/// wait goes behind.
fn value_met(wait: &crate::list::ValueWait) -> Option<[u64; 2]> {
    if wait.met() {
        return Some([0; 2]);
    }
    if crate::host::late() { crate::host::late_met(wait) } else { None }
}

fn queue<'a>(this: This) -> &'a Queue {
    // SAFETY: called from queue methods only.
    unsafe { &*this.cast::<Queue>() }
}

pub(crate) extern "system" fn create(
    _: This,
    desc: *const QueueDesc,
    iid: *const Iid,
    out: *mut This,
) -> HRESULT {
    // SAFETY: the title passes a description (null is tolerated).
    let Some(&desc) = (unsafe { desc.as_ref() }) else {
        return E_INVALIDARG;
    };
    tracing::debug!(?desc, "queues: command queue made");
    let queue = Box::new(Queue {
        object: if crate::device::newer() {
            Object::new(&NEWER_FUNCTIONS)
        } else {
            Object::new(&FUNCTIONS)
        },
        kind: desc.kind,
        desc,
        held: Default::default(),
    });
    object::hand_out(QUEUE, queue, iid, &QUEUE_IIDS, out)
}

/// The console's queue description: an engine or pipe and a queue on it
/// in place of PC's priority and node mask.
#[repr(C)]
#[derive(Debug, Clone, Copy)]
pub(crate) struct QueueDescX {
    kind: u32,
    flags: u32,
    engine_or_pipe: u32,
    queue: u32,
}

/// Device method `CreateCommandQueueX`. The host picks engines itself, so
/// the queue is created as on PC.
pub(crate) extern "system" fn create_x(
    this: This,
    desc: *const QueueDescX,
    iid: *const Iid,
    out: *mut This,
) -> HRESULT {
    // SAFETY: the title passes a description (null is tolerated).
    let Some(&x) = (unsafe { desc.as_ref() }) else {
        return E_INVALIDARG;
    };
    tracing::debug!(desc = ?x, "queues: console command queue made");
    let desc = QueueDesc {
        kind: x.kind,
        priority: 0,
        flags: x.flags,
        nodes: 1,
    };
    create(this, &desc, iid, out)
}

extern "system" fn query(this: This, iid: *const Iid, out: *mut This) -> HRESULT {
    object::answer(
        QUEUE,
        iid,
        object::is(iid, &QUEUE_IIDS).then_some(this),
        out,
    )
}
/// The title's release of a queue reference. The last one frees the queue,
/// which may still be in [`WAITING`]; whoever reads a queue through that
/// list holds [`RELEASING`] (a pass of [`release_held`], from its copy of
/// the list to its end) or the list's own lock (the memory value watcher,
/// the stall report). So the last release takes both, in a pass's order,
/// takes the queue off the list and frees it before either is let go: no
/// one finds it there freed. A release that leaves a reference takes
/// neither.
extern "system" fn release(this: This) -> u32 {
    let _layer = crate::deuxetages::call(crate::deuxetages::Kind::CallRest);
    let left = object::release_boxed_held::<Queue, _>(this, || {
        crate::submitahead::drain(crate::submitahead::Drain::Release);
        let one = releasing(Releaser::Queue);
        let mut waiting = lock(&WAITING);
        waiting.retain(|&q| q != this as usize);
        WAITING_LEN.store(waiting.len(), Ordering::Release);
        (one, waiting)
    });
    // `LARP_OPT_RELEASE_HELD`: a holder of `RELEASING` too, so it reads the
    // flag a pass that left it set ([`RECHECK`]).
    if crate::renderopt::release_held() && RECHECK.load(Ordering::SeqCst) {
        release_held(false, Releaser::Queue);
    }
    left
}

/// Runs the lists' host lists and waits for them (decision 0007). A queue
/// that waits for a fence keeps them until the fence is reached.
extern "system" fn execute(this: This, count: u32, lists: *const This) {
    if lists.is_null() {
        return;
    }
    let _timed = crate::framewaits::call(crate::framewaits::Call::Execute);
    // HNH build (`LARP_HNH_DEUX_ETAGES`, counts): the call on the title's thread.
    let _layer = crate::deuxetages::call(crate::deuxetages::Kind::CallRest);
    let _c30_execute = c30_frame::execute();
    crate::deuxetages::submitted();
    if let Some(host) = crate::host::host() {
        // SAFETY: the title passes `count` lists.
        let lists = unsafe { std::slice::from_raw_parts(lists, count as usize) };
        // HNH build (`LARP_HNH_DEUX_ETAGES=envoi`, P1 step 2): lists all
        // written down are closed here, and larp-submit-ahead waits for
        // their translation ([`submit_behind`]).
        if !this.is_null()
            && crate::deuxetages::envoi()
            && crate::list::thin_on()
            && crate::list::thin_all_written(lists)
        {
            larp_tracy::title_thread_name("title: submits");
            let _zones = crate::submitzones::enter(crate::submitzones::Place::Queue);
            submit_behind(this, lists);
            return;
        }
        // Lists whose calls are written down: the lists of ours made from them.
        let made;
        let lists = if crate::list::thin_on() {
            made = crate::list::thin_submitted(lists);
            &made[..]
        } else {
            lists
        };
        larp_tracy::title_thread_name("title: submits");
        let _zones = crate::submitzones::enter(crate::submitzones::Place::Queue);
        #[cfg(feature = "diagnostics")]
        crate::passes::submitted(
            this as usize,
            if this.is_null() { u32::MAX } else { queue(this).kind },
            lists.iter().flat_map(|&l| crate::list::host_parts(l)),
        );
        if !this.is_null() {
            submit_cut(this, lists);
            return;
        }
        crate::submitahead::drain(crate::submitahead::Drain::Other);
        let kept = hold(this, || {
            let (taken, order) = crate::list::detach(lists);
            Held::Run(taken, order, [0; 2])
        });
        // Diagnostics: the order submissions are made in, next to the
        // commands of the frame's `ops` file (which are in recording order).
        #[cfg(feature = "diagnostics")]
        crate::capture::op(this as usize, || {
            let kind = (!this.is_null()).then(|| queue(this).kind);
            // The lists as the frame's other lines name them (their host sides).
            let named: Vec<String> = lists
                .iter()
                .map(|&l| match crate::list::host_list(l) {
                    Some(h) => format!("{:#x}", std::ptr::from_ref(h) as usize),
                    None => format!("title {l:?}"),
                })
                .collect();
            format!("SUBMIT queue kind {kind:?} held {kept} lists {named:?}")
        });
        if kept {
            return;
        }
        let host_lists: Vec<_> = lists
            .iter()
            .flat_map(|&l| crate::list::host_lists_of(l))
            .collect();
        {
            let _prepare = crate::deuxetages::measure(crate::deuxetages::Kind::Prepare);
            host.execute(&host_lists);
        }
        crate::list::tables_done(lists);
        // What the lists wrote at the bottom of the pipe may be a fence
        // another queue waits for.
        release_held(false, Releaser::Queue);
        return;
    }
    let _ = this;
    static ONCE: AtomicBool = AtomicBool::new(false);
    if !ONCE.swap(true, Ordering::Relaxed) {
        tracing::warn!(count, "queues: command lists submitted with no host device to run them");
    }
}

/// A present's plane as the title fills it (`frame_submit_thread_main`,
/// 72 bytes each): frame token, the plane's resources, then the part of
/// each that is shown and where on the screen (the title gives the whole
/// of one resource over the whole screen, `crate::planes`) and its colour
/// space.
#[repr(C)]
pub(crate) struct Plane {
    token: u64,
    count: u32,
    resources: *const This,
    _source: *const u8,
    _placement: *const u8,
    colour_space: u32,
    _rest: [u32; 7],
}
const _: () = assert!(std::mem::size_of::<Plane>() == 72);
/// Submission tagged with the frame it belongs to `(count, lists, frame
/// token, flags)`; frames are paced elsewhere, so it runs as a plain one.
extern "system" fn execute_x(this: This, count: u32, lists: *const This, _token: u64, _flags: u32) {
    execute(this, count, lists);
}
/// Signal with sync settings for the top and bottom of the pipe; our
/// submissions are complete when they return, so it signals at once.
extern "system" fn signal2_x(
    this: This,
    fence: This,
    value: u64,
    _bottom: *const u8,
    _top: *const u8,
) -> HRESULT {
    signal(this, fence, value)
}
/// Markers and events only matter to profilers.
extern "system" fn marker(_: This) {}
extern "system" fn signal(this: This, fence: This, value: u64) -> HRESULT {
    if fence.is_null() {
        return E_INVALIDARG;
    }
    let _zones = crate::submitzones::enter(crate::submitzones::Place::Signal);
    let _timed = crate::framewaits::call(crate::framewaits::Call::Signal);
    let _layer = crate::deuxetages::call(crate::deuxetages::Kind::CallRest);
    crate::framewaits::signalled(fence as usize, value);
    // HNH build (`LARP_HNH_DEUX_ETAGES=reste`, P1 step 4): always behind,
    // so that what queues hold never runs on the title's thread from here.
    if !this.is_null() && (crate::submitahead::busy() || crate::deuxetages::reste()) {
        let (queue, fence) = (this as usize, crate::fence::FenceRef::retain(fence));
        crate::submitahead::push_call(move || {
            let _ = signal_now(queue as This, fence.as_this(), value);
        });
        return S_OK;
    }
    signal_now(this, fence, value)
}

fn signal_now(this: This, fence: This, value: u64) -> HRESULT {
    // A queue that waits signals after what it holds.
    if hold(this, || Held::Signal(crate::fence::FenceRef::retain(fence), value)) {
        return S_OK;
    }
    // Behind the submissions sent to the card and not waited for: the
    // fence is set when they are settled.
    if crate::host::late_signal(fence as usize, value) {
        return S_OK;
    }
    let _ = this;
    crate::fence::signal(fence, value)
}
/// From here on the queue runs nothing it is given until `fence` reaches
/// `value`: how the console orders work between queues (the title's
/// compute queue waits for the depth the graphics queue draws). Our
/// submissions run when they are made, so a wait for a value already
/// reached is nothing; otherwise what the queue is given next is held
/// ([`Held`]) until a signal or a list's bottom-of-pipe write gets the
/// fence there.
pub(crate) extern "system" fn wait(this: This, fence: This, value: u64) -> HRESULT {
    if fence.is_null() {
        return E_INVALIDARG;
    }
    let _zones = crate::submitzones::enter(crate::submitzones::Place::Wait);
    let _timed = crate::framewaits::call(crate::framewaits::Call::Wait);
    let _layer = crate::deuxetages::call(crate::deuxetages::Kind::CallRest);
    // HNH build (`LARP_HNH_DEUX_ETAGES=reste`, P1 step 4): always behind, as a Signal.
    if !this.is_null() && (crate::submitahead::busy() || crate::deuxetages::reste()) {
        let (queue, fence) = (this as usize, crate::fence::FenceRef::retain(fence));
        crate::submitahead::push_call(move || wait_now(queue as This, fence.as_this(), value));
        return S_OK;
    }
    wait_now(this, fence, value);
    S_OK
}

fn wait_now(this: This, fence: This, value: u64) {
    if !this.is_null() {
        let now = crate::fence::value(fence);
        // Whether the title uses this at all (the first calls).
        {
            static CALLS: AtomicU64 = AtomicU64::new(0);
            if CALLS.fetch_add(1, Ordering::Relaxed) < 8 {
                tracing::debug!(kind = queue(this).kind, now, value, "queues: a queue is told to wait for a fence");
            }
        }
        #[cfg(feature = "diagnostics")]
        crate::capture::op(this as usize, || format!("WAIT queue kind {} for fence {fence:?} value {value} (now {now})", queue(this).kind));
        let behind = {
            let mut held = lock(&queue(this).held);
            let behind = !held.is_empty() || now < value;
            if behind {
                held.push_back(Held::Wait(crate::fence::FenceRef::retain(fence), value));
            }
            behind
        };
        if behind {
            static SEEN: AtomicU64 = AtomicU64::new(0);
            if SEEN.fetch_add(1, Ordering::Relaxed) < 8 {
                tracing::debug!(
                    kind = queue(this).kind,
                    now,
                    value,
                    "queues: a queue waits for a fence not reached yet"
                );
            }
        }
        if behind {
            mark_waiting(this);
            // The fence may have got there meanwhile.
            release_held(false, Releaser::Queue);
        }
    }
    let _ = (this, value);
}
/// Ticks per second of GPU timestamps (see [`Written::GpuTimestamp`]).
extern "system" fn timestamp_frequency(_: This, out: *mut u64) -> HRESULT {
    if out.is_null() {
        return E_INVALIDARG;
    }
    // SAFETY: checked non-null.
    unsafe { out.write(TIMESTAMP_FREQUENCY) };
    S_OK
}
const TIMESTAMP_FREQUENCY: u64 = 100_000_000;

/// What a list's bottom-of-pipe write stores when the list has run.
#[derive(Debug, Clone, Copy)]
pub(crate) enum Written {
    Value(u64),
    /// The GPU clock: [`TIMESTAMP_FREQUENCY`] ticks per second since the
    /// process started (our GPU work is done on the CPU's timeline).
    GpuTimestamp,
    /// The CPU's performance counter.
    SystemTimestamp,
    /// The qword at this address of a mapped host buffer the list keeps,
    /// as the list's work left it (a host structure's compacted size).
    Mapped(usize),
    /// The answer of a title query at this address (`crate::query`), as
    /// the lists that counted it left it.
    Answer(usize),
    /// Into the layer's own memory, not the title's (`crate::query`'s
    /// answers): this value.
    Own(u64),
    /// Into the layer's own memory: the qword there plus the one at this
    /// address of a mapped host buffer the list keeps (a host query's
    /// count).
    Add(usize),
}

impl Written {
    /// Stores the low `bytes` (4 or 8) of the value at `at`.
    pub(crate) fn write(self, at: *mut u8, bytes: usize) {
        // The layer's own words: an aligned qword held while the list that
        // writes it is.
        let own = || {
            // SAFETY: as above.
            unsafe { &*at.cast::<std::sync::atomic::AtomicU64>() }
        };
        match self {
            Written::Own(v) => {
                own().store(v, std::sync::atomic::Ordering::Relaxed);
                return;
            }
            Written::Add(from) => {
                // SAFETY: a qword of a mapping the list keeps.
                let n = unsafe { std::ptr::read_volatile(from as *const u64) };
                own().fetch_add(n, std::sync::atomic::Ordering::Relaxed);
                return;
            }
            _ => {}
        }
        let value = match self {
            Written::Value(v) => v,
            Written::GpuTimestamp => {
                static START: std::sync::OnceLock<std::time::Instant> = std::sync::OnceLock::new();
                let elapsed = START.get_or_init(std::time::Instant::now).elapsed();
                (elapsed.as_nanos() / (1_000_000_000 / u128::from(TIMESTAMP_FREQUENCY))) as u64
            }
            Written::SystemTimestamp => system_timestamp(),
            // SAFETY: a mapped buffer the list keeps until its reset.
            Written::Mapped(from) => unsafe { std::ptr::read_volatile(from as *const u64) },
            Written::Answer(from) => crate::query::landed(from),
            Written::Own(_) | Written::Add(_) => return,
        };
        // SAFETY: the title names writable GPU memory (unified with ours).
        unsafe {
            if bytes == 4 {
                at.cast::<u32>().write_unaligned(value as u32);
            } else {
                at.cast::<u64>().write_unaligned(value);
            }
        }
        // Into a live piece's system copy: the piece does not see it
        // (counted).
        #[cfg(feature = "diagnostics")]
        crate::pieces::ours(at as usize, bytes, crate::pieces::Ours::BottomOfPipe);
        // Into the heap fed in the card's memory: likewise.
        crate::heapfeed::layer_wrote(at as usize, bytes);
    }
}

fn system_timestamp() -> u64 {
    let mut count = 0;
    // SAFETY: a valid out pointer.
    unsafe { windows_sys::Win32::System::Performance::QueryPerformanceCounter(&mut count) };
    count as u64
}

/// Frames presented so far.
static FRAMES: AtomicU64 = AtomicU64::new(0);

/// What runs after each present, on the presenting thread, once the host's
/// Present has returned (`larp-hle` gameinput: the time from a change of
/// pad state to the presents after it).
static ON_PRESENT: std::sync::OnceLock<fn()> = std::sync::OnceLock::new();

/// Sets what runs after each present.
pub fn on_present(hook: fn()) {
    let _ = ON_PRESENT.set(hook);
}

/// Frames presented so far ([`FRAMES`]).
pub(crate) fn presented() -> u64 {
    FRAMES.load(Ordering::Relaxed)
}

/// HNH, essais seulement : une image de plus est présentée, comme [`present`] la compte. Sans elle,
/// rien de ce qui se garde pour l'image en cours n'est jamais rendu (`crate::allocators`).
#[cfg(test)]
pub(crate) fn hnh_presentee() -> u64 {
    FRAMES.fetch_add(1, Ordering::Relaxed) + 1
}

/// Shows the planes' first resources in our window, the later planes laid
/// over the first (`crate::planes`).
///
/// shortcut: every plane whole over the whole window, whatever part and
/// placement its parameters give; the sources expected in the common
/// state.
extern "system" fn present(
    _: This,
    planes: u32,
    plane_parameters: *const Plane,
    _parameters: *const u8,
) -> HRESULT {
    let _c30_present = c30_frame::present();
    larp_tracy::title_thread_name("title: presents");
    let _zones = crate::submitzones::enter(crate::submitzones::Place::Present);
    let _timed = crate::framewaits::call(crate::framewaits::Call::Present);
    // HNH build (`LARP_HNH_DEUX_ETAGES`, counts): the thread that presents is the title's submitting thread.
    crate::deuxetages::presenting();
    // HNH (`LARP_HNH_ATTENDRE_MONDE`): an arrival's world is made before its picture shows, on every way of presenting.
    crate::pipeline::hnh_arrivee::presente();
    let _layer = crate::deuxetages::call(crate::deuxetages::Kind::CallRest);
    // HNH build (`LARP_HNH_DEUX_ETAGES=presentation`, P1 step 3): made on
    // larp-submit-ahead behind the frame's submissions, without a drain here.
    if (crate::deuxetages::presentation() && plain_present()) || essai_sans_attente() {
        present_behind(planes, plane_parameters);
        return S_OK;
    }
    if generation_derriere(planes, plane_parameters) {
        return S_OK;
    }
    let now_c21 = c21_pacing::begin();
    let c23_before = crate::submitahead::c23_frontier();
    crate::submitahead::drain(crate::submitahead::Drain::Present);
    let c23_after = crate::submitahead::c23_frontier();
    let direct_us = now_c21.map(|t| t.elapsed().as_micros() as u64);
    #[cfg(feature = "diagnostics")]
    crate::copystat::present_begins();
    #[cfg(feature = "diagnostics")]
    crate::passrec::present_begins();
    // The present is sent ahead too: what waits for a value a flight will
    // write runs behind that flight, and nothing is settled here; what a
    // queue holds runs in its own order before anything is forced.
    if crate::host::late() {
        release_held(false, Releaser::Present);
    }
    // shortcut: what a queue still holds at a present runs now, whatever
    // its fence or memory value: a wait is not kept across frames.
    //
    // On the console the queue that stands at a wait stays there, and the
    // present, posted behind it on the same queue, waits with it. The one
    // wait the title leaves to time is its CPU gate:
    // the frame's
    // graphics lists wait on the GPU for the gate word, which a write-back
    // job stores, and nothing on the title's CPU waits for that job before
    // the present of the same frame is posted. So only time orders the
    // gate's store before the present; on the console the present simply
    // runs once the queue has passed the gate. Serving that faithfully
    // means a present held in the queue behind the wait and made by another
    // thread once the queue reaches it. The layer instead runs, at the
    // present, everything a queue still holds, the wait passed unmet. A
    // run's log shows when it happens: "a wait for a memory value was not
    // met at a present" (each wait passed so, the first 16) and "a queue
    // still held a submission at a present" (once).
    release_held(true, Releaser::Present);
    // HNH build (`LARP_HNH_DEUX_ETAGES`, counts): the title's frame ends where the present itself begins.
    crate::deuxetages::frame_done();
    let frame = FRAMES.fetch_add(1, Ordering::Relaxed) + 1;
    let total_draws = crate::draw::drawn();
    present_counts(frame, total_draws);
    crate::c23_chain::frame(frame, c23_before, c23_after);
    crate::hnh_chemin::image(frame);
    crate::hnh_longues::image(frame);
    c21_pacing::finish(total_draws, direct_us);
    let world = crate::draw::presented(total_draws);
    crate::hnh_essais::image(frame, total_draws, world);
    crate::capture::frame_drew(frame, world);
    #[cfg(feature = "diagnostics")]
    if crate::capture::listed(frame) {
        crate::capture::dump_targets(frame);
    }
    if planes > 0 && !plane_parameters.is_null() {
        // SAFETY: the title passes `planes` plane descriptions.
        let all = unsafe { std::slice::from_raw_parts(plane_parameters, planes as usize) };
        // Under HDR10 with two planes (Series S), `frame_end` passes the sRGB HUD
        // plane first and the HDR10 scene plane (DXGI_COLOR_SPACE_RGB_FULL_G2084_NONE_P2020 = 12)
        // second. The HDR10 scene is the base and the HUD blends over it.
        const HDR10_COLOUR_SPACE: u32 = 12;
        let base = all
            .iter()
            .position(|p| p.colour_space == HDR10_COLOUR_SPACE && p.count > 0 && !p.resources.is_null())
            .unwrap_or(0);
        if let Some(plane) = all.get(base)
            && plane.count > 0
            && !plane.resources.is_null()
            // SAFETY: the plane lists `count` resources.
            && let resource = unsafe { *plane.resources }
            && let Some((texture, _)) = crate::resource::host_side(resource)
            && let Some(host) = crate::host::host()
        {
            #[cfg(feature = "diagnostics")]
            if crate::capture::listed(frame) {
                tracing::debug!(frame, resource = ?resource, layouts = ?texture.layouts(), "present: a captured frame's picture");
            }
            // The remaining planes, laid over the base plane in order.
            let over: Vec<_> = all
                .iter()
                .enumerate()
                .filter(|&(i, _)| i != base)
                // SAFETY: each plane lists `count` resources.
                .filter_map(|(_, plane)| unsafe {
                    (plane.count > 0 && !plane.resources.is_null())
                        .then(|| crate::resource::host_copy(*plane.resources))
                        .flatten()
                })
                .collect();
            let host_present = crate::deuxetages::measure(crate::deuxetages::Kind::HostPresent);
            let mut outer1911 = crate::host::gpt1911::Span::begin(frame, true);
            let reflex = crate::reflex::present_begin();
            if let Some(s) = &mut outer1911 { s.to(1); }
            let shown = host.present(&texture, &over, frame);
            if let Some(s) = &mut outer1911 { s.to(2); }
            crate::reflex::present_end(reflex);
            drop(host_present);
            drop(outer1911);
            #[cfg(feature = "diagnostics")]
            blinks(frame, resource, shown, total_draws);
            #[cfg(not(feature = "diagnostics"))]
            let _ = shown;
        }
    }
    // Diagnostics: the pass recorder's frame, triggers and saves.
    #[cfg(feature = "diagnostics")]
    crate::passrec::presented(frame);
    if let Some(hook) = ON_PRESENT.get() {
        hook();
    }
    // The profiler's frame: from present to present.
    larp_tracy::frame_mark();
    S_OK
}
/// At a present's frame number: every power of two, the draws and
/// dispatches since the last line (both of [`present`]'s ways).
fn present_counts(frame: u64, total_draws: u64) {
    crate::shading_rate::line(frame);
    if frame.is_power_of_two() {
        let (draws, dispatches) = crate::list::take_counts();
        let (drawn, dispatched) = {
            static DRAWN: AtomicU64 = AtomicU64::new(0);
            static DISPATCHED: AtomicU64 = AtomicU64::new(0);
            let since = |last: &AtomicU64, now: u64| now - last.swap(now, Ordering::Relaxed);
            (
                since(&DRAWN, total_draws),
                since(&DISPATCHED, crate::draw::dispatched()),
            )
        };
        tracing::debug!(
            frame,
            draws,
            drawn,
            dispatches,
            dispatched,
            "present: draws and dispatches since the last line, and those run on the host"
        );
        if frame >= 256 {
            let (hits, misses) = crate::shader_cache::counts();
            tracing::debug!(hits, misses, "shaders: from the cache and translated so far");
        }
    }
}

/// Keep presentation on the caller for any active or pending generator.
/// Only an idle Streamline swap chain may opt into the bounded path.
fn plain_present() -> bool {
    // Explicit direct presentation for the regression control. Also works
    // when Streamline was not requested. Never bypass a generator's guard.
    if crate::cadence_gpt::force_direct() {return false;}
    let xe = crate::xefg::on() || crate::xefg::presents();
    let warp = crate::framewarp::active();
    let generation = crate::dlssfg::asked_or_running() || !crate::dlssfg::idle();
    let safe = if crate::cadence_gpt::trial() {
        // `LARP_HNH_SL_PRESENT`: this rule alone. A generator asked for or
        // running keeps the title's thread (`dlssfg` starts none on the worker).
        crate::cadence_gpt::eligible(
            crate::streamline::active(),
            true,
            generation,
            xe,
            warp,
        )
    } else {
        streamline_allows_behind(crate::streamline::active(), crate::dlssfg::fg_sl_deux_etages, crate::dlssfg::dlss_in_use)
            && !xe
            && !warp
            && generation_allows_behind(generation, crate::dlssfg::fg_deux_etages)
            && !crate::dlssfg::vulkan_start_pending()
    };
    // DLSS 5 Neural Rendering (VODKA 0.7.6, off by default) reads its inputs
    // where the title presents.
    c21_pacing::choose(safe && crate::dlss::nr::epoch() == 0)
}

/// HNH, l'essai `presente` ([`crate::hnh_essais`]) : cette image part sans que le fil du jeu attende
/// ses envois, comme avec `LARP_HNH_DEUX_ETAGES=presentation`. HNH GPT le refuse toujours, par
/// `LARP_HNH_DIRECT_PRESENT=1` et parce que le kit de NVIDIA est chargé : ces deux refus sont levés
/// ici, et eux seuls. Un générateur d'images demandé ou en marche garde le fil du jeu.
fn essai_sans_attente() -> bool {
    use crate::hnh_essais::{Essai, allume};
    allume(Essai::Presente)
        && crate::deuxetages::envoi()
        && crate::cadence_gpt::eligible(
            crate::streamline::active(),
            true,
            crate::dlssfg::asked_or_running() || crate::dlssfg::dlss_in_use() || !crate::dlssfg::idle(),
            crate::xefg::on() || crate::xefg::presents(),
            crate::framewarp::active(),
        )
        && !crate::dlssfg::vulkan_start_pending()
        && crate::dlss::nr::epoch() == 0
}

/// HNH (`LARP_HNH_GENERATION_DERRIERE`, [`crate::hnh_generation`]) : l'image confiée à `larp-submit-ahead` alors que le DLSS en
/// génère, comme [`present_behind`] le fait sans génération ; seulement si rien ne change, sinon faux : [`present`] vide la file
/// et présente lui-même. L'interrupteur coupé, rien d'autre qu'une lecture.
fn generation_derriere(planes: u32, plane_parameters: *const Plane) -> bool {
    if !crate::hnh_generation::allumee() {
        return false;
    }
    // Celle d'avant d'abord : ce qu'elle a laissé (le nombre, une pause, la taille) décide de celle-ci.
    crate::submitahead::wait_present();
    let Some(shown) = shown(planes, plane_parameters) else { return false };
    let Some(portee) = crate::hnh_generation::decider(&shown.texture) else { return false };
    crate::deuxetages::frame_done();
    crate::hnh_chemin::image(FRAMES.load(Ordering::Relaxed) + 1);
    crate::hnh_longues::fil_du_jeu();
    let reflex = crate::reflex::present_taken();
    crate::submitahead::push_present(move || present_made(Some(shown), reflex, Some(portee)));
    true
}

/// HNH build (chantier 7): with the layer's own frame generation asked for
/// or running (`generation`; Streamline, Intel's swap chain and Frame Warp
/// are left out before), a present goes behind only with
/// `LARP_HNH_FG_DEUX_ETAGES`, its inputs then reaching the presents in line;
/// the variable is read only then. Without generation: as P1 made it.
fn generation_allows_behind(generation: bool, fg_in_line: impl FnOnce() -> bool) -> bool {
    !generation || fg_in_line()
}

/// HNH build (chantier 7, FG-7): Streamline set up keeps the present on the
/// title's thread (P1's rule) unless `LARP_HNH_FG_SL_DEUX_ETAGES` is on and
/// DLSS-G is not in use; the variable and DLSS-G's state are read only with
/// Streamline set up.
fn streamline_allows_behind(
    streamline: bool,
    sl_in_line: impl FnOnce() -> bool,
    dlss_in_use: impl FnOnce() -> bool,
) -> bool {
    !streamline || (sl_in_line() && !dlss_in_use())
}

/// HNH build (P1 step 3): what a present shows, taken on the title's thread
/// from its plane parameters (its own again once the call returns): the
/// base plane's host copy and the planes laid over it, in order, as
/// [`present`] takes them.
struct Shown {
    texture: std::sync::Arc<crate::resource::HostTexture>,
    over: Vec<std::sync::Arc<crate::resource::HostTexture>>,
    #[cfg_attr(not(feature = "diagnostics"), allow(dead_code))]
    resource: usize,
}

// SAFETY: host textures are host D3D12 resources, free-threaded, whose own
// state is under their locks; the lists that name them already hold them on
// the threads that translate and on `larp-submit-ahead`.
unsafe impl Send for Shown {}

fn shown(planes: u32, plane_parameters: *const Plane) -> Option<Shown> {
    if planes == 0 || plane_parameters.is_null() {
        return None;
    }
    // SAFETY: the title passes `planes` plane descriptions.
    let all = unsafe { std::slice::from_raw_parts(plane_parameters, planes as usize) };
    // As in [`present`]: under HDR10 the scene plane is the base.
    const HDR10_COLOUR_SPACE: u32 = 12;
    let base = all
        .iter()
        .position(|p| p.colour_space == HDR10_COLOUR_SPACE && p.count > 0 && !p.resources.is_null())
        .unwrap_or(0);
    let plane = all.get(base)?;
    if plane.count == 0 || plane.resources.is_null() {
        return None;
    }
    // SAFETY: the plane lists `count` resources.
    let resource = unsafe { *plane.resources };
    let (texture, _) = crate::resource::host_side(resource)?;
    crate::host::host()?;
    let over = all
        .iter()
        .enumerate()
        .filter(|&(i, _)| i != base)
        // SAFETY: each plane lists `count` resources.
        .filter_map(|(_, plane)| unsafe {
            (plane.count > 0 && !plane.resources.is_null())
                .then(|| crate::resource::host_copy(*plane.resources))
                .flatten()
        })
        .collect();
    Some(Shown { texture, over, resource: resource as usize })
}

/// HNH build (`LARP_HNH_DEUX_ETAGES=presentation`, P1 step 3, with `envoi`):
/// the title's present returns without waiting for the frame's submissions.
/// On its thread: the present before is waited for (at most one in flight),
/// the frame's counts end, what the planes show is taken, and Reflex's frame
/// (the next origin event begins another). On `larp-submit-ahead`, behind
/// the frame's submissions ([`present_made`]): what [`present`] does after
/// its drain, the frame numbered there as before.
fn present_behind(planes: u32, plane_parameters: *const Plane) {
    crate::submitahead::wait_present();
    crate::deuxetages::frame_done();
    // HNH, la sonde du chemin : l'image finit ici, où le fil du jeu repart ; plus tard, sur
    // `larp-submit-ahead`, les premiers travaux de la suivante seraient comptés avec elle. Aucune
    // autre image n'est en vol : celle-ci portera le numéro suivant ([`present_made`]).
    crate::hnh_chemin::image(FRAMES.load(Ordering::Relaxed) + 1);
    crate::hnh_longues::fil_du_jeu();
    let shown = shown(planes, plane_parameters);
    let reflex = if shown.is_some() { crate::reflex::present_taken() } else { 0 };
    crate::submitahead::push_present(move || present_made(shown, reflex, None));
}

/// [`present_behind`]'s second half, on `larp-submit-ahead`. `portee` : le nombre d'images que [`generation_derriere`] a décidé
/// de générer pour celle-ci.
fn present_made(shown: Option<Shown>, reflex: u64, portee: Option<u32>) {
    let c23_before = crate::c23_chain::ticket();
    let c23_after = c23_before;
    let direct_us = None;
    #[cfg(feature = "diagnostics")]
    crate::copystat::present_begins();
    #[cfg(feature = "diagnostics")]
    crate::passrec::present_begins();
    // As in [`present`]: what the queues hold runs first, in their order,
    // then whatever they still hold.
    if crate::host::late() {
        release_held(false, Releaser::Present);
    }
    release_held(true, Releaser::Present);
    let frame = FRAMES.fetch_add(1, Ordering::Relaxed) + 1;
    let total_draws = crate::draw::drawn();
    present_counts(frame, total_draws);
    crate::c23_chain::frame(frame, c23_before, c23_after);
    crate::hnh_longues::image(frame);
    c21_pacing::finish(total_draws, direct_us);
    let world = crate::draw::presented(total_draws);
    crate::hnh_essais::image(frame, total_draws, world);
    crate::capture::frame_drew(frame, world);
    #[cfg(feature = "diagnostics")]
    if crate::capture::listed(frame) {
        crate::capture::dump_targets(frame);
    }
    if let Some(shown) = shown
        && let Some(host) = crate::host::host()
    {
        #[cfg(feature = "diagnostics")]
        if crate::capture::listed(frame) {
            tracing::debug!(frame, resource = ?(shown.resource as This), layouts = ?shown.texture.layouts(), "present: a captured frame's picture");
        }
        let host_present = crate::deuxetages::measure(crate::deuxetages::Kind::HostPresent);
        let mut outer1911 = crate::host::gpt1911::Span::begin(frame, true);
        let reflex = crate::reflex::present_made(reflex);
        if let Some(s) = &mut outer1911 { s.to(1); }
        let made = crate::hnh_generation::confiee(portee, || {
            host.present(&shown.texture, &shown.over, frame)
        });
        if let Some(s) = &mut outer1911 { s.to(2); }
        crate::reflex::present_end(reflex);
        drop(host_present);
        drop(outer1911);
        #[cfg(feature = "diagnostics")]
        blinks(frame, shown.resource as This, made, total_draws);
        #[cfg(not(feature = "diagnostics"))]
        let _ = made;
        // HNH : l'image et ses plans vivent jusqu'à ce que la carte ait fini de les copier, même si le jeu les a rendus
        // entre-temps (il a repris la main avant que la copie vers l'écran soit partie).
        crate::host::retire(shown);
    }
    #[cfg(feature = "diagnostics")]
    crate::passrec::presented(frame);
    if let Some(hook) = ON_PRESENT.get() {
        hook();
    }
    larp_tracy::frame_mark();
}

/// Diagnostics: logs a presented frame that is black after one that was
/// not, with what was presented and how many draws ran since.
#[cfg(feature = "diagnostics")]
fn blinks(frame: u64, resource: This, shown: Option<bool>, drawn: u64) {
    static LAST: std::sync::Mutex<(bool, u64, u64)> = std::sync::Mutex::new((false, 0, 0));
    let mut last = LAST.lock().unwrap_or_else(|e| e.into_inner());
    let black = shown.unwrap_or(false);
    let draws = crate::draw::take_frame();
    if black && !last.0 {
        last.2 += 1;
        tracing::debug!(
            frame,
            resource = ?resource,
            draws = drawn - last.1,
            copied = shown.is_some(),
            black_frames = last.2,
            levels = ?crate::capture::recent_levels(),
            "present: a black frame after a frame that was not"
        );
        for d in draws {
            tracing::trace!("present: black frame {frame}, draw: {d}");
        }
        AFTER.store(frame + 6, Ordering::Relaxed);
    }
    // Six frames on: the levels around it (a fade or a single drop).
    static AFTER: AtomicU64 = AtomicU64::new(0);
    if AFTER.load(Ordering::Relaxed) == frame {
        tracing::debug!(frame, levels = ?crate::capture::recent_levels(), "present: levels six frames after the black frame");
    }
    *last = (black, drawn, last.2);
}

extern "system" fn desc(this: This, out: *mut QueueDesc) {
    if !out.is_null() {
        // SAFETY: checked non-null; the title passes room for a description.
        unsafe { out.write(queue(this).desc) };
    }
}

/// The queue methods by their slot in older titles' queues (the 2020-era
/// layout): IUnknown 3, object 4, device child 1, queue 26 (12 as on PC,
/// then console ones).
const METHODS: [(usize, *const ()); 14] = [
    (0, query as *const ()),
    (2, release as *const ()),
    (7, object::parent_device as *const ()), // 0x38
    (10, execute as *const ()),              // 0x50
    (11, marker as *const ()),               // 0x58 set marker
    (12, marker as *const ()),               // 0x60 begin event
    (13, marker as *const ()),               // 0x68 end event
    (14, signal as *const ()),               // 0x70
    (15, wait as *const ()),                 // 0x78
    (16, timestamp_frequency as *const ()),  // 0x80
    (26, desc as *const ()),                 // 0xd0
    // 29 (0xe8) `CopyPageMappingsBatchX`: the title's streaming pager calls
    // it, and it does not run (`crate::pager`); a call is said by the
    // slot's report.
    (30, present as *const ()),              // 0xf0
    (33, execute_x as *const ()),            // 0x108
    (32, signal2_x as *const ()),            // 0x100
];

/// Newer titles' queues have two more methods before Signal, which moved
/// from 0x70 to 0x80: every slot from 0x70 on is two later (taken here as
/// starting exactly at 0x70, the methods before it kept in place).
/// Inferred from the title's calls: Signal 0x80 `(fence,
/// value)`, timestamp frequency 0x90 (title+0x24841a6), suspend and resume
/// 0xb8/0xc0, PresentX 0x100, the frame-token submission 0x118 `(count,
/// lists, token, flags)` (title+0x24821dd).
const fn newer_slot(slot: usize) -> usize {
    if slot >= 14 { slot + 2 } else { slot }
}

/// The table has the newer queues' length, 38 methods (to 0x128): a call of
/// one we do not have is answered and said, not a jump past the table.
const fn queue_table(newer: bool) -> [*const (); 38] {
    let mut f = object::d3d12_object(object::missing_table::<QUEUE, 38>());
    let mut i = 0;
    while i < METHODS.len() {
        let (slot, method) = METHODS[i];
        f[if newer { newer_slot(slot) } else { slot }] = method;
        i += 1;
    }
    f
}

static FUNCTIONS: Table<38> = Table(queue_table(false));
static NEWER_FUNCTIONS: Table<38> = Table(queue_table(true));

#[cfg(test)]
mod tests {
    use super::*;

    /// HNH build (chantier 7, `LARP_HNH_FG_DEUX_ETAGES`): without the
    /// variable, a present with frame generation asked for or running stays
    /// on the title's thread (P1's rule); with it, it may go behind. Without
    /// generation the variable is not even read: P1's present, unchanged.
    #[test]
    fn fg_in_line_lets_the_layers_own_generation_present_behind() {
        let read = std::cell::Cell::new(0);
        for fg_in_line in [false, true] {
            let asked = || {
                read.set(read.get() + 1);
                fg_in_line
            };
            assert!(generation_allows_behind(false, asked));
            assert_eq!(read.get(), 0, "no generation: the variable is not read");
            assert_eq!(generation_allows_behind(true, || fg_in_line), fg_in_line);
        }
    }

    /// HNH build (chantier 7, FG-7, `LARP_HNH_FG_SL_DEUX_ETAGES`): without
    /// Streamline, nothing is read and the present may go behind (P1); with
    /// it, only with the variable and DLSS-G not in use.
    #[test]
    fn fg_sl_in_line_needs_the_variable_and_dlss_g_not_in_use() {
        let read = std::cell::Cell::new(0);
        let count = || {
            read.set(read.get() + 1);
            true
        };
        assert!(streamline_allows_behind(false, count, || true));
        assert_eq!(read.get(), 0, "no Streamline: the variable is not read");
        for sl_in_line in [false, true] {
            for dlss in [false, true] {
                assert_eq!(streamline_allows_behind(true, || sl_in_line, || dlss), sl_in_line && !dlss);
            }
        }
    }

    /// A held wait and a held signal keep a reference of their own to their
    /// fence (#3033): the title may release its last one first. Draining
    /// drops it; so does releasing the queue that still holds them.
    #[test]
    fn queued_wait_and_signal_retain_fence_until_drained_or_queue_released() {
        let _guard = QUEUE_TEST.lock().unwrap_or_else(|e| e.into_inner());
        let make_fence = |initial: u64| -> This {
            let mut out: This = std::ptr::null();
            assert_eq!(
                crate::fence::create(std::ptr::null(), initial, 0, &crate::fence::FENCE_IIDS[0], &mut out),
                S_OK
            );
            out
        };
        let make_queue = || -> This {
            let desc = QueueDesc { kind: 0, priority: 0, flags: 0, nodes: 0 };
            let mut q: This = std::ptr::null();
            assert_eq!(create(std::ptr::null(), &raw const desc, &QUEUE_IIDS[0], &mut q), S_OK);
            q
        };
        let release_com = |obj: This| -> u32 {
            // SAFETY: a live object of ours; slot 2 of its table is Release.
            let rel: extern "system" fn(This) -> u32 = unsafe { std::mem::transmute(*(*obj).table().add(2)) };
            rel(obj)
        };
        let refs = |obj: This| -> u32 {
            object::add_ref(obj);
            release_com(obj)
        };

        let (q, gate, signalled) = (make_queue(), make_fence(0), make_fence(0));
        assert_eq!(refs(gate), 1);
        assert_eq!(wait(q, gate, 1), S_OK);
        assert_eq!(refs(gate), 2, "a held wait retains its fence");
        assert_eq!(signal(q, signalled, 3), S_OK);
        assert_eq!(refs(signalled), 2, "a held signal retains its fence");

        // The title lets its own reference go while the wait is held: the
        // fence lives until the wait is drained.
        assert_eq!(release_com(gate), 1);
        assert_eq!(crate::fence::value(gate), 0);

        crate::fence::set(gate, 1);
        release_held(false, Releaser::Fence);
        assert_eq!(crate::fence::value(signalled), 3);
        assert_eq!(refs(signalled), 1, "a drained signal drops its reference");
        assert!(lock(&queue(q).held).is_empty());
        assert_eq!(release_com(signalled), 0);
        assert_eq!(release_com(q), 0);

        // A queue released with a wait still held drops the fence's reference.
        let (q, gate) = (make_queue(), make_fence(0));
        assert_eq!(wait(q, gate, 1), S_OK);
        assert_eq!(refs(gate), 2);
        assert_eq!(release_com(q), 0);
        assert_eq!(refs(gate), 1, "releasing the queue drops held fence references");
        assert_eq!(release_com(gate), 0);
    }
}
