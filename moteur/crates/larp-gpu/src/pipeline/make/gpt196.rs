// Optional, in-world hints on thin recording. No draw history mutation, no
// sync compilation, no pipeline address retained outside the existing Arc.
use super::*;
static ENABLE: OnceLock<bool> = OnceLock::new();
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
pub(crate) fn enabled() -> bool {
    *ENABLE.get_or_init(|| std::env::var_os("HNH_GPT_196_HINT").is_some_and(|v| v == "1"))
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
    if GIVEN.load(Ordering::Relaxed) >= CAP || WAITING.load(Ordering::Relaxed) >= 4 {
        return;
    }
    let free = avail_memory_headroom();
    let Ok(mut queue) = QUEUE.try_lock() else {
        return;
    };
    if !admits(
        GIVEN.load(Ordering::Relaxed),
        WAITING.load(Ordering::Relaxed),
        free,
    ) || p.asked.load(Ordering::Relaxed) != u64::MAX
        || p.made.get().is_some()
        || p.queue_state.load(Ordering::Relaxed) != NOT_QUEUED
        || p.hinted.load(Ordering::Relaxed)
    {
        return;
    }
    // Hint jobs remain below real draws in the existing queue. The original
    // requested path can promote/claim them. Publish only under QUEUE.
    p.hinted.store(true, Ordering::Relaxed);
    if queue.push(p, QUEUED) != Some(true) {
        p.hinted.store(false, Ordering::Relaxed);
        return;
    }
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
        (if ready { &HIT } else { &LATE }).fetch_add(1, Ordering::Relaxed);
    }
}
pub(super) fn waited(d: Duration) {
    let us = d.as_micros() as u64;
    WAIT.fetch_add(1, Ordering::Relaxed);
    WAIT_US.fetch_add(us, Ordering::Relaxed);
    LONGEST.fetch_max(us, Ordering::Relaxed);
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
pub(super) fn unavailable(p:&Pending,terminal:bool,site4:bool) {
    let i=if terminal {0} else {unavailable_index(false,p.computes(),p.base.is_some(),
        p.is_async_geometry(),p.graphics_state().is_some_and(|g| g.targets.NumRenderTargets==0))};
    UNAVAILABLE[i].fetch_add(1,Ordering::Relaxed);
    if site4 {
        crate::c21_omissions::mesh(crate::c21_omissions::Cause::lookup(i));
    }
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
    let [hints, hot, late, waits, us, max_us] =
        [&QUEUED_COUNT, &HIT, &LATE, &WAIT, &WAIT_US, &LONGEST].map(take);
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
