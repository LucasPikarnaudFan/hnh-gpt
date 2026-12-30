// Optional, in-world hints on thin recording. No draw history mutation, no
// sync compilation, no pipeline address retained outside the existing Arc.
use super::*;
static ENABLE: OnceLock<bool> = OnceLock::new();
static C29: OnceLock<bool> = OnceLock::new();
static C31: OnceLock<bool> = OnceLock::new();
static C31_DENIED: Mutex<Option<Instant>> = Mutex::new(None);
static C31_HINTS: [AtomicU64; 2] = [const { AtomicU64::new(0) }; 2];
static C31_WAITS: [AtomicU64; 4] = [const { AtomicU64::new(0) }; 4];

#[inline]
fn c31() -> bool {
    *C31.get_or_init(|| crate::c31_profile::selected("LARP_HNH_C31_PSO"))
}
// One ticket per first-use hint. A real request already keeps its own PSO,
// so only still-speculative jobs need a budget. A racing missed first-use
// notification can only reduce the remaining budget.
static USED: AtomicU64 = AtomicU64::new(0);
const C29_MAX_UNUSED: u64 = 96;

#[inline]
fn c29() -> bool {
    *C29.get_or_init(|| std::env::var_os("LARP_HNH_C29_PSO").is_some_and(|v| v == "1"))
}

fn c29_room(given: u64, used: u64, waiting: u64, workers: u64) -> bool {
    // At most three hints including queued + in progress. Never take the
    // last concurrency slot on a small PC. Real requests always promote.
    given.saturating_sub(used) < C29_MAX_UNUSED && waiting < workers.saturating_sub(1).min(3)
}

const C29_REFUSAL: Duration = Duration::from_millis(50);
// Never cache a positive result. Racing callers skip the opportunity rather
// than queue behind a memory query. Not held when taking QUEUE.
static C29_REFUSED: Mutex<Option<Instant>> = Mutex::new(None);

fn c29_fits(unused: u64, waiting: u64, headroom: Option<(u64, u64)>) -> bool {
    let Some((commit, physical)) = headroom else { return false; };
    let free = commit.min(physical);
    if free < PRELOAD_DRAWN_FLOOR_BYTES.max(3 << 30) {
        return false;
    }
    if free < PRELOAD_UNSEEN_FLOOR_BYTES {
        return waiting == 0 && unused < 8;
    }
    true
}

fn c29_probe(
    refused: &mut Option<Instant>, now: Instant, unused: u64, waiting: u64,
    sample: impl FnOnce() -> Option<(u64, u64)>,
) -> Option<(u64, u64)> {
    if refused.is_some_and(|at| now.saturating_duration_since(at) < C29_REFUSAL) {
        return None;
    }
    let fresh = sample();
    if !c29_fits(unused, waiting, fresh) {
        *refused = Some(now);
        return None;
    }
    *refused = None;
    fresh
}

fn c29_admit(p: &Pending, waiting: u64, workers: u64, headroom: Option<(u64,u64)>) -> bool {
    let given = GIVEN.load(Ordering::Relaxed);
    let used = USED.load(Ordering::Relaxed);
    p.warmed.load(Ordering::Relaxed)
        && c29_room(given, used, waiting, workers)
        && c29_fits(given.saturating_sub(used), waiting, headroom)
}

// QUEUE is held. Never set asked here, never change the request lane or
// retain another pointer. Stale/duplicate hints cannot create another job.
fn enqueue_hint(q: &mut Queue, p: &Arc<Pending>) -> bool {
    if p.asked.load(Ordering::Relaxed) != u64::MAX || p.made.get().is_some()
        || p.queue_state.load(Ordering::Relaxed) != NOT_QUEUED || p.hinted.load(Ordering::Relaxed) {
        return false;
    }
    p.hinted.store(true, Ordering::Relaxed);
    if q.push(p, QUEUED) != Some(true) {
        p.hinted.store(false, Ordering::Relaxed);
        return false;
    }
    true
}
static GIVEN: AtomicU64 = AtomicU64::new(0);
static QUEUED_COUNT: AtomicU64 = AtomicU64::new(0);
static HIT: AtomicU64 = AtomicU64::new(0);
static LATE: AtomicU64 = AtomicU64::new(0);
static WAIT: AtomicU64 = AtomicU64::new(0);
static WAIT_US: AtomicU64 = AtomicU64::new(0);
static LONGEST: AtomicU64 = AtomicU64::new(0);
static FAIL: [AtomicU64; 8] = [const { AtomicU64::new(0) }; 8];
const CAP: u64 = 384;
const MIB: u64 = 1 << 20;

#[inline]
fn legacy() -> bool {
    *ENABLE.get_or_init(|| c29() || std::env::var_os("HNH_GPT_196_HINT").is_some_and(|v| v == "1"))
}

#[inline]
pub(crate) fn enabled() -> bool {
    legacy() || c31()
}

// Only reached after the same ownership, shader and startup checks as legacy
// hints. No Arc or pointer is cached here. Even cold, a hint must use the
// existing QUEUED lane, not the synchronous draw path or a detached job.
fn c31_hint(p: &Arc<Pending>) {
    let Some(graphics) = p.graphics_state() else { return; };
    if p.lasting() { return; }
    let Some(target) = c31_pso::target(
        graphics.targets.NumRenderTargets,
        graphics.is_depth_tested_geometry(),
        p.shaders.iter().any(|s| s.stage == "mesh"),
    ) else { return; };
    let fits = || {
        let workers = WORKERS.load(Ordering::Relaxed).min(in_world_worker_cap() as u64);
        let unused = GIVEN.load(Ordering::Relaxed).saturating_sub(USED.load(Ordering::Relaxed));
        c31_pso::room(target, workers, WAITING.load(Ordering::Relaxed), unused)
    };
    if !fits() { return; }
    {
        let Ok(mut denied) = C31_DENIED.try_lock() else { return; };
        if !c31_pso::enough(&mut denied, Instant::now(), avail_memory_headroom) { return; }
    }
    let Ok(mut q) = QUEUE.try_lock() else { return; };
    if bulk_building() || !q.requested.is_empty() || !q.compute_queued.is_empty() || !fits()
        || !enqueue_hint(&mut q, p) {
        return;
    }
    let index = match target { c31_pso::Target::NoColor => 0, c31_pso::Target::Mesh => 1 };
    C31_HINTS[index].fetch_add(1, Ordering::Relaxed);
    publish_hint(q);
}

fn admits(n: u64, pending: u64, free: Option<(u64, u64)>) -> bool {
    n < CAP
        && pending < 4
        && free.is_some_and(|(commit, phys)| commit >= 2048 * MIB && phys >= 1024 * MIB)
}

pub(crate) fn hint(p: &Arc<Pending>) {
    if p.made.get().is_some()
        || p.hinted.load(Ordering::Relaxed)
        || p.queue_state.load(Ordering::Relaxed) != NOT_QUEUED
        || p.asked.load(Ordering::Relaxed) != u64::MAX
        || p.computes()
        || p.base.is_some()
        || p.shaders.is_empty()
        || bulk_building()
        || WORKERS.load(Ordering::Relaxed) == 0
        || super::super::skipped_shader(&p.shaders).is_some()
    {
        return;
    }
    let warm = c29();
    if c31() && c31_pso::supplement(legacy(), warm, p.warmed.load(Ordering::Relaxed)) {
        return c31_hint(p);
    }
    let workers = if warm { WORKERS.load(Ordering::Relaxed).min(in_world_worker_cap() as u64) } else { 0 };
    let waiting = WAITING.load(Ordering::Relaxed);
    let given = GIVEN.load(Ordering::Relaxed);
    if warm {
        if !p.warmed.load(Ordering::Relaxed)
            || !c29_room(given, USED.load(Ordering::Relaxed), waiting, workers) {
            return;
        }
    } else if given >= CAP || waiting >= 4 {
        return;
    }
    let free = if warm {
        let Ok(mut denied) = C29_REFUSED.try_lock() else { return; };
        let unused = given.saturating_sub(USED.load(Ordering::Relaxed));
        let Some(fresh) = c29_probe(&mut denied, Instant::now(), unused, waiting, avail_memory_headroom)
            else { return; };
        Some(fresh)
    } else {
        avail_memory_headroom()
    };
    let Ok(mut queue) = QUEUE.try_lock() else {
        return;
    };
    let waiting = WAITING.load(Ordering::Relaxed);
    if warm {
        if bulk_building() || !queue.requested.is_empty() || !queue.compute_queued.is_empty()
            || !c29_admit(p, waiting, workers, free) {
            return;
        }
    } else if !admits(GIVEN.load(Ordering::Relaxed), waiting, free) {
        return;
    }
    if !enqueue_hint(&mut queue, p) {
        return;
    }
    publish_hint(queue);
}

fn publish_hint(queue: std::sync::MutexGuard<'_, Queue>) {
    GIVEN.fetch_add(1, Ordering::Relaxed);
    QUEUED_COUNT.fetch_add(1, Ordering::Relaxed);
    PEAK.fetch_max(
        WAITING.fetch_add(1, Ordering::Relaxed) + 1,
        Ordering::Relaxed,
    );
    drop(queue);
    for work in Work::wake_targets(QUEUED) {
        work.signal().notify_one();
    }
}

pub(super) fn first(p: &Pending, ready: bool) {
    if p.hinted.load(Ordering::Relaxed) {
        if c29() || c31() { USED.fetch_add(1, Ordering::Relaxed); }
        (if ready { &HIT } else { &LATE }).fetch_add(1, Ordering::Relaxed);
    }
}
pub(super) fn waited(d: Duration) {
    let us = d.as_micros() as u64;
    WAIT.fetch_add(1, Ordering::Relaxed);
    WAIT_US.fetch_add(us, Ordering::Relaxed);
    LONGEST.fetch_max(us, Ordering::Relaxed);
}
pub(super) fn note_c31_wait(made_here: bool, d: Duration) {
    if !c31() { return; }
    let index = if made_here { 0 } else { 2 };
    C31_WAITS[index].fetch_add(1, Ordering::Relaxed);
    C31_WAITS[index+1].fetch_add(d.as_micros() as u64, Ordering::Relaxed);
}
#[cold]
pub(crate) fn miss(i: usize) {
    FAIL[i].fetch_add(1, Ordering::Relaxed);
}
// Count lookup results, not unique pipelines or visible artifacts. The
// terminal/pending distinction uses the exact OnceLock read returned by ready.
static UNAVAILABLE: [AtomicU64;6]=[const { AtomicU64::new(0) };6];
fn unavailable_index(terminal:bool,compute:bool,variant:bool,geometry:bool,zero_targets:bool)->usize {
    if terminal {0} else if compute {1} else if variant {2} else if geometry {3}
    else if zero_targets {4} else {5}
}
#[cold]
pub(super) fn unavailable(p:&Pending,terminal:bool,site:crate::c21_omissions::Site) {
    let i=if terminal {0} else {unavailable_index(false,p.computes(),p.base.is_some(),
        p.is_async_geometry(),p.graphics_state().is_some_and(|g| g.targets.NumRenderTargets==0))};
    UNAVAILABLE[i].fetch_add(1,Ordering::Relaxed);
    if i==3 {crate::hnh_connus::absent(&p.key,crate::frame::current());}
    crate::c21_omissions::note(site,crate::c21_omissions::Cause::lookup(i));
}
#[test]
fn gpt1919_lookups_are_exclusive() {
    for bits in 0u32..32 {
        let i=unavailable_index(bits&1!=0,bits&2!=0,bits&4!=0,bits&8!=0,bits&16!=0);
        assert_eq!(i,(bits.trailing_zeros() as usize).min(5));
    }
}
pub(crate) fn report() {
    let take = |c: &AtomicU64| c.swap(0, Ordering::Relaxed);
    if C32_FIRST.load(Ordering::Relaxed) != 0 || C32_PUBLISHED.load(Ordering::Relaxed) != 0
        || C32_PROMOTED.load(Ordering::Relaxed) != 0 {
        let [first, published, promoted] =
            [&C32_FIRST, &C32_PUBLISHED, &C32_PROMOTED].map(take);
        tracing::info!(first, published, promoted, "hnh c32 pipe");
    }
    if c31() {
        let [no_color, mesh] = C31_HINTS.each_ref().map(take);
        let [local_count, local_us, other_count, other_us] = C31_WAITS.each_ref().map(take);
        tracing::info!(no_color, mesh, local_count, local_us, other_count, other_us,
            "hnh c31 pso enabled=true");
    }
    let [hints, hot, late, waits, us, max_us] =
        [&QUEUED_COUNT, &HIT, &LATE, &WAIT, &WAIT_US, &LONGEST].map(take);
    if c29() && (hints + hot + late > 0) {
        let issued = GIVEN.load(Ordering::Relaxed);
        let used = USED.load(Ordering::Relaxed);
        tracing::info!(issued, used, outstanding = issued.saturating_sub(used), "hnh c29 pso warm");
    }
    let failures = FAIL.each_ref().map(take);
    let causes=UNAVAILABLE.each_ref().map(take);
    if causes.iter().any(|&v|v!=0) {
        let [terminal,compute,variant,geometry,zero_targets,other]=causes;
        tracing::info!(terminal,compute,variant,geometry,zero_targets,other,"hnh gpt1919 unavailable pipeline lookups");
    }
    if hints + hot + late + waits > 0 || failures.iter().any(|&v| v != 0) {
        tracing::info!(
            "hnh gpt196 load hints={hints} hot={hot} late={late} waits={waits} us={us} max_us={max_us} failures={failures:?}"
        );
    }
}
#[cfg(test)]
mod gpt196_tests {
    use super::*;
    #[test]
    fn budget() {
        let free = Some((2048 * MIB, 1024 * MIB));
        assert!(admits(CAP - 1, 3, free));
        assert!(!admits(CAP, 0, free));
        assert!(!admits(0, 4, free));
        assert!(!admits(0, 0, None));
        assert!(!admits(0, 0, Some((2048 * MIB - 1, 1024 * MIB))));
        assert!(!admits(0, 0, Some((2048 * MIB, 1024 * MIB - 1))));
    }
    #[test]
    fn c29_budget_and_concurrency() {
        assert!(!c29_room(0,0,0,0));
        assert!(!c29_room(0,0,0,1));
        assert!(c29_room(0,0,0,2));
        assert!(!c29_room(0,0,1,2));
        assert!(!c29_room(0,0,3,16));
        assert!(!c29_room(1096,1000,0,4));
        assert!(c29_room(1096,1001,2,4));
    }
    #[test]
    fn c29_warm_only_and_memory() {
        let p = Pending::new(vec![], None);
        let f = PRELOAD_UNSEEN_FLOOR_BYTES;
        assert!(!c29_admit(&p,0,4,Some((f,f))));
        p.warmed.store(true,Ordering::Relaxed);
        assert!(c29_admit(&p,0,4,Some((f,f))));
        assert!(c29_admit(&p,0,4,Some((f-1,f))));
        assert!(!c29_admit(&p,1,4,Some((f,f-1))));
        assert!(!c29_admit(&p,0,1,Some((f,f))));
        assert!(!c29_admit(&p,0,4,None));
    }
    #[test]
    fn c29_small_budget_and_cutoff() {
        let lo = PRELOAD_DRAWN_FLOOR_BYTES.max(3 << 30);
        let hi = PRELOAD_UNSEEN_FLOOR_BYTES;
        assert!(!c29_fits(0,0,None));
        assert!(!c29_fits(0,0,Some((lo-1,hi))));
        assert!(!c29_fits(0,0,Some((hi,lo-1))));
        assert!(c29_fits(7,0,Some((lo,lo))));
        assert!(!c29_fits(8,0,Some((hi-1,hi))));
        assert!(!c29_fits(0,1,Some((hi,hi-1))));
        assert!(c29_fits(8,1,Some((hi,hi))));
    }
    #[test]
    fn c29_only_denials_are_cached() {
        let mut denied = None;
        let t = Instant::now();
        let later = t + C29_REFUSAL;
        let f = Some((3 << 30, 4 << 30));
        assert_eq!(c29_probe(&mut denied,t,0,0,||None),None);
        assert_eq!(c29_probe(&mut denied,t+Duration::from_millis(49),0,0,||panic!()),None);
        assert_eq!(c29_probe(&mut denied,later,0,0,||f),f);
        assert_eq!(c29_probe(&mut denied,later,0,1,||f),None);
        assert_eq!(c29_probe(&mut denied,later,0,0,||panic!()),None);
        assert_eq!(c29_probe(&mut denied,later+C29_REFUSAL,0,0,||f),f);
    }
    #[test]
    fn c29_actual_worker_queue_priority() {
        let mut q = Queue::new();
        let p = Arc::new(Pending::new(vec![], None));
        let r = Arc::new(Pending::new(vec![], None));
        p.warmed.store(true,Ordering::Relaxed);
        assert!(enqueue_hint(&mut q, &p));
        assert!(!enqueue_hint(&mut q, &p));
        assert_eq!(q.push(&r, REQUESTED), Some(true));
        assert!(Arc::ptr_eq(&q.pop(0).unwrap(), &r));
        assert_eq!(q.push(&p, REQUESTED), Some(false));
        assert!(Arc::ptr_eq(&q.pop(1).unwrap(), &p));
        assert!(q.pop(0).is_none());
        assert!(!enqueue_hint(&mut q, &p));
        assert_eq!(p.asked.load(Ordering::Relaxed), u64::MAX);
    }
    #[test]
    fn c29_no_hint_after_first_use() {
        let mut q = Queue::new();
        let p = Arc::new(Pending::new(vec![], None));
        p.asked.store(23,Ordering::Relaxed);
        assert!(!enqueue_hint(&mut q, &p));
        assert!(!p.hinted.load(Ordering::Relaxed));
        assert!(q.pop(0).is_none());
    }
    #[test]
    fn warmed_hint_promotes_only_once() {
        let mut q = Queue::new();
        let p = Arc::new(Pending::new(vec![], None));
        p.warmed.store(true, Ordering::Relaxed);
        assert!(q.push(&p, QUEUED).is_none());
        p.hinted.store(true, Ordering::Relaxed);
        assert_eq!(q.push(&p, QUEUED), Some(true));
        assert!(q.push(&p, QUEUED).is_none());
        assert_eq!(q.push(&p, REQUESTED), Some(false));
        assert!(q.push(&p, REQUESTED).is_none());
        assert!(Arc::ptr_eq(&q.pop_requested(0).unwrap(), &p));
        assert!(q.pop(0).is_none());
        assert_eq!(p.asked.load(Ordering::Relaxed), u64::MAX);
    }
}
