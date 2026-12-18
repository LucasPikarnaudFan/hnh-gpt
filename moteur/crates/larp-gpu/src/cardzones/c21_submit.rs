//! C21 A1. Opt-in, bounded correlation for the existing CARD_TIMES samples.
//! No added GPU query, CPU/GPU wait, drawing, timestamp readback or fence.
//! Host submission and cardzones first-send numbers are distinct domains.
use std::cell::Cell;
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

pub(crate) fn enabled() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| std::env::var("LARP_HNH_C21_GPU_GAPS").as_deref() == Ok("1"))
}

#[derive(Clone, Copy)]
struct Work {
    ticket: u64,
    queued: Instant,
    began: Instant,
}
thread_local! { static WORK: Cell<Option<Work>> = const { Cell::new(None) }; }
pub(crate) struct Guard(Option<Work>);
impl Drop for Guard {
    fn drop(&mut self) {
        WORK.set(self.0);
    }
}

/// Scope exactly one FIFO item, including all of its cut groups. The
/// ticket identifies execution context, not a held list's original author.
pub(crate) fn enter(ticket: u64, queued: Instant, began: Instant) -> Guard {
    Guard(WORK.replace(Some(Work {
        ticket,
        queued,
        began,
    })))
}

const N: usize = 4096;
const EDGES: usize = 7;

#[derive(Clone, Copy, Debug, Default)]
struct Event {
    host: u64,
    queue: usize,
    fifo: u64,
    presents_at_entry: u64,
    own: bool,
    runs: usize,
    lists: usize,
    boundaries: usize,
    after: [u64; 2],
    // Ages at the last dependency hook, nanoseconds in the Instant clock.
    ages: [u64; EDGES],
    send_bracket_ns: u64,
}
#[derive(Clone, Copy)]
struct Sample {
    id: u64,
    event: Event,
}
type Slot = Mutex<Option<Sample>>;
fn slots() -> &'static [Slot] {
    static DATA: OnceLock<Box<[Slot]>> = OnceLock::new();
    DATA.get_or_init(|| (0..N).map(|_| Mutex::new(None)).collect())
}
static DROPPED: AtomicU64 = AtomicU64::new(0);
fn read(data: &[Slot], id: u64) -> Option<Event> {
    let slot = data[(id as usize) % data.len()].try_lock().ok()?;
    slot.filter(|s| s.id == id).map(|s| s.event)
}
fn write(data: &[Slot], id: u64, event: Event) -> bool {
    let Ok(mut slot) = data[(id as usize) % data.len()].try_lock() else {
        return false;
    };
    *slot = Some(Sample { id, event });
    true
}

pub(crate) struct Start {
    work: Option<Work>,
    at: Instant,
    presented: u64,
}
pub(crate) fn start(presented: u64) -> Start {
    // Allocate once, outside the queue lock where possible.
    let _ = slots();
    Start {
        work: WORK.get(),
        at: Instant::now(),
        presented,
    }
}
fn ns(d: Duration) -> u64 {
    d.as_nanos().min(u128::from(u64::MAX)) as u64
}

impl Start {
    /// 'prepared' follows CPU preparation; 'ready' follows queue waits and
    /// prefix packing. The current implementation timestamps the first
    /// execute of this host group only, not each internal fence boundary.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn sent(
        self,
        id: u64,
        host: u64,
        queue: usize,
        own: bool,
        runs: usize,
        lists: usize,
        boundaries: usize,
        after: [u64; 2],
        locked: Instant,
        started: Instant,
        prepared: Instant,
        ready: Instant,
        issued: Instant,
    ) {
        if id == 0 {
            return;
        }
        let work = self.work.unwrap_or(Work {
            ticket: 0,
            queued: self.at,
            began: self.at,
        });
        let times = [
            work.queued,
            work.began,
            self.at,
            locked,
            started,
            prepared,
            ready,
        ];
        if !times.is_sorted() || issued < ready {
            DROPPED.fetch_add(1, Relaxed);
            return;
        }
        let event = Event {
            host,
            queue,
            fifo: work.ticket,
            presents_at_entry: self.presented,
            own,
            runs,
            lists,
            boundaries,
            after,
            ages: times.map(|instant| ns(ready.duration_since(instant))),
            send_bracket_ns: ns(issued.duration_since(ready)),
        };
        if !write(slots(), id, event) {
            DROPPED.fetch_add(1, Relaxed);
        }
    }
}

/// Project the CPU phase edges onto the card clock. Treating 'ready' as
/// 'sent' places all earlier edges at their latest possible position,
/// within the CPU send bracket plus the existing clock calibration error.
/// Phases: before observation, FIFO, worker before Host::submit, entry,
/// pre-preparation, preparation including waits, prepared to first send.
/// No phase is interpreted as recoverable work.
fn split(reach: u64, start: u64, sent: u64, hz: u64, ages: [u64; EDGES]) -> Option<[u64; EDGES]> {
    if hz == 0
        || start <= reach
        || sent <= reach
        || ages[EDGES - 1] != 0
        || ages.windows(2).any(|p| p[0] < p[1])
    {
        return None;
    }
    let mut left = reach;
    Some(ages.map(|age| {
        let ticks =
            (u128::from(age) * u128::from(hz) / 1_000_000_000).min(u128::from(u64::MAX)) as u64;
        let edge = sent.saturating_sub(ticks).clamp(reach, start);
        let width = edge - left;
        left = edge;
        width
    }))
}

#[derive(Clone, Copy, Default)]
struct Peak {
    before: u64,
    current: u64,
    event: Event,
    window: u64,
    wait_mask: u8,
    reach: u64,
    sent: u64,
    start: u64,
    gpu_end: u64,
    unsent: u64,
    stages: [u64; EDGES],
}
#[derive(Default)]
pub(super) struct Meter {
    queue: usize,
    hz: u64,
    candidates: u64,
    joins: u64,
    extrapolated: u64,
    missing_ticks: u64,
    stages: [u64; EDGES],
    top: [Peak; 4],
}
impl Meter {
    pub(super) fn new(queue: usize, hz: u64) -> Self {
        Self {
            queue,
            hz,
            ..Self::default()
        }
    }

    /// Called only by the original contiguous-chain, unsent branch.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn observe(
        &mut self,
        before: u64,
        current: u64,
        window: u64,
        wait_mask: u8,
        extrapolated: bool,
        reach: u64,
        sent: u64,
        start: u64,
        gpu_end: u64,
    ) {
        let unsent = sent.min(start).saturating_sub(reach);
        if unsent == 0 {
            return;
        }
        self.candidates += 1;
        if extrapolated {
            self.extrapolated += 1;
            self.missing_ticks += unsent;
            return;
        }
        let Some((event, stages)) = read(slots(), current)
            .filter(|e| e.queue == self.queue && current != 0 && start <= gpu_end)
            .and_then(|e| split(reach, start, sent, self.hz, e.ages).map(|s| (e, s)))
        else {
            self.missing_ticks += unsent;
            return;
        };
        self.joins += 1;
        for (sum, v) in self.stages.iter_mut().zip(stages) {
            *sum += v;
        }
        let mut row = Peak {
            before,
            current,
            event,
            window,
            wait_mask,
            reach,
            sent,
            start,
            gpu_end,
            unsent,
            stages,
        };
        for saved in &mut self.top {
            if row.unsent > saved.unsent {
                std::mem::swap(saved, &mut row);
            }
        }
    }

    pub(super) fn report(&self, chain_cuts: u64) {
        let dropped = DROPPED.swap(0, Relaxed);
        tracing::info!(
            queue=self.queue, hz=self.hz, candidates=self.candidates, joins=self.joins, chain_cuts,
            tail_excluded=self.extrapolated, unmatched_ticks=self.missing_ticks, dropped_global=dropped,
            phase_ticks=?self.stages, "hnh c21 GPU unsent v1"
        );
        for p in self.top.iter().filter(|p| p.unsent > 0) {
            let e = &p.event;
            tracing::info!(
                queue=self.queue, hz=self.hz, window=p.window, presents_at_entry=e.presents_at_entry,
                fifo=e.fifo, host=e.host, own=e.own, previous_send=p.before, send=p.current,
                runs=e.runs, lists=e.lists, boundaries=e.boundaries, after=?e.after, wait_mask=p.wait_mask,
                reach=p.reach, sent=p.sent, gpu_start=p.start, gpu_end=p.gpu_end,
                ages_ns=?e.ages, bracket_ns=e.send_bracket_ns, unsent_ticks=p.unsent,
                phase_ticks=?p.stages, "hnh c21 GPU gap v1"
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn c21_edges_sum_to_only_the_uncounted_pre_send_gap() {
        for hz in [10_000_000, 1_000_000_000, 2_500_000_000, u64::MAX] {
            for reach in 0..15 {
                for sent in 1..36 {
                    for start in 1..30 {
                        let s = split(reach, start, sent, hz, [17, 14, 9, 7, 5, 3, 0]);
                        if reach >= start.min(sent) {
                            assert!(s.is_none());
                        } else {
                            assert_eq!(s.unwrap().iter().sum::<u64>(), sent.min(start) - reach);
                        }
                    }
                }
            }
        }
        assert_eq!(
            split(50, 150, 120, 1_000_000_000, [80, 60, 55, 50, 45, 5, 0]),
            Some([0, 10, 5, 5, 5, 40, 5])
        );
        assert!(split(1, 2, 2, 0, [0; 7]).is_none());
        assert!(split(1, 2, 2, 10, [1, 2, 0, 0, 0, 0, 0]).is_none());
    }
    #[test]
    fn c21_bounded_no_stale_identity_and_no_lock_wait() {
        let data = [Mutex::new(None)];
        assert!(write(&data, 1, Event::default()));
        assert!(write(&data, 2, Event::default()));
        assert!(read(&data, 1).is_none());
        assert!(read(&data, 2).is_some());
        let _held = data[0].lock().unwrap();
        assert!(!write(&data, 3, Event::default()));
        assert!(read(&data, 2).is_none());
    }
    #[test]
    fn c21_fifo_ticket_scoped_and_joins_exact_or_unknown() {
        let t = Instant::now();
        {
            let _guard = enter(24, t, t);
            {
                let _nested = enter(25, t, t);
                assert_eq!(WORK.get().unwrap().ticket, 25);
            }
            assert_eq!(WORK.get().unwrap().ticket, 24);
            let start = start(91);
            let now = t.max(Instant::now()) + Duration::from_millis(2);
            start.sent(1011, 11, 0, false, 2, 3, 0, [3, 7], now, now, now, now, now);
        }
        assert!(WORK.get().is_none());
        assert_eq!(read(slots(), 1011).unwrap().fifo, 24);
        let mut m = Meter::new(0, 1_000_000_000);
        for id in [1011, 0, 1013] {
            m.observe(99, id, 2, 1, false, 10, 50, 60, 70);
        }
        m.observe(99, 1011, 2, 1, true, 10, 50, 60, 70);
        m.observe(99, 1011, 2, 1, false, 60, 50, 70, 80);
        assert_eq!(
            (m.candidates, m.joins, m.extrapolated, m.missing_ticks),
            (4, 1, 1, 120)
        );
        assert_eq!(m.stages.iter().sum::<u64>(), 40);
        assert_eq!(m.top[0].event.host, 11);
        let mut other = Meter::new(1, 1_000_000_000);
        other.observe(99, 1011, 2, 1, false, 10, 50, 60, 70);
        assert_eq!(other.joins, 0);
    }
}
