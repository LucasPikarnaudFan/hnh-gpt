//! C21 v1, a failure is reported from the exact observation which rejected
//! this mesh. Never read a PSO a second time, never retain a handle or wait
//! on a production lock. The sample is restricted to the private bench.
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
use std::sync::{Mutex, OnceLock};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Cause {
    Skipped,
    Missing,
    OtherKind,
    Bind,
    Inputs,
    Terminal,
    Compute,
    Variant,
    Geometry,
    NoColor,
    Other,
    Unsupported,
}

#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub(crate) enum Site { Other, Mesh, Indexed }
impl Site {
    pub(crate) fn plain(mesh:bool)->Self{ if mesh {Self::Mesh} else {Self::Other} }
}

impl Cause {
    // Same mutually exclusive order as gpt196::unavailable_index.
    pub(crate) fn lookup(i: usize) -> Self {
        match i {
            0 => Self::Terminal,
            1 => Self::Compute,
            2 => Self::Variant,
            3 => Self::Geometry,
            4 => Self::NoColor,
            _ => Self::Other,
        }
    }
}

fn enabled() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| std::env::var("LARP_HNH_C21_OMISSIONS").as_deref() == Ok("1"))
}

const N: usize = 64;
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Refusal {
    begun: u64,
    presented: u64,
    cause: Cause,
    count: u64,
}
struct Ledger {
    entries: [Option<Refusal>; N],
    used: usize,
}

impl Ledger {
    const fn new() -> Self {
        Self {
            entries: [None; N],
            used: 0,
        }
    }
    fn push(&mut self, begun: u64, presented: u64, cause: Cause) -> bool {
        if let Some(Some(last)) = self.entries[..self.used].last_mut()
            && last.cause == cause
            && last.begun == begun
            && last.presented == presented
            && let Some(n) = last.count.checked_add(1)
        {
            last.count = n;
            return true;
        }
        if self.used == N {
            return false;
        }
        self.entries[self.used] = Some(Refusal {
            begun,
            presented,
            cause,
            count: 1,
        });
        self.used += 1;
        true
    }
}

struct Sample {
    ledger: Mutex<Ledger>,
    lost: AtomicU64,
}
impl Sample {
    const fn new() -> Self {
        Self {
            ledger: Mutex::new(Ledger::new()),
            lost: AtomicU64::new(0),
        }
    }
    fn note(&self, begun: u64, presented: u64, cause: Cause) {
        if let Ok(mut q) = self.ledger.try_lock()
            && q.push(begun, presented, cause)
        {
            return;
        }
        self.lost.fetch_add(1, Relaxed);
    }
    fn take(&self) -> Option<(Ledger, u64)> {
        let mut q = self.ledger.try_lock().ok()?;
        if q.used == 0 && self.lost.load(Relaxed) == 0 {
            return None;
        }
        Some((
            std::mem::replace(&mut *q, Ledger::new()),
            self.lost.swap(0, Relaxed),
        ))
    }
}
static SAMPLE: Sample = Sample::new();
static INDEXED: Sample = Sample::new();

fn destination(site:Site)->Option<&'static Sample>{
    match site {Site::Mesh=>Some(&SAMPLE), Site::Indexed=>Some(&INDEXED), Site::Other=>None}
}

#[cold]
pub(crate) fn note(site:Site,cause:Cause) {
    if let Some(s)=destination(site) && enabled() {
        s.note(crate::frame::current(), crate::queue::presented(), cause);
    }
}

pub(crate) fn report() {
    if enabled() && let Some((q,lost))=INDEXED.take(){
        for r in q.entries[..q.used].iter().flatten(){
            tracing::info!(begun=r.begun, presented=r.presented, reason=?r.cause, n=r.count, "hnh c27 indexed refused");
        }
        if lost!=0 {tracing::warn!(lost, "hnh c27 indexed lost");}
    }
    if enabled()
        && let Some((q, lost)) = SAMPLE.take()
    {
        // begun and presented are separate samples; neither is an interval index.
        for r in q.entries[..q.used].iter().flatten() {
            tracing::info!(begun=r.begun, presented=r.presented, reason=?r.cause, n=r.count, "hnh c21 mesh refused");
        }
        if lost != 0 {
            tracing::warn!(lost, "hnh c21 mesh lost");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn c21_exact_cause_and_generation() {
        let s = Sample::new();
        s.note(1, 0, Cause::lookup(3));
        s.note(1, 0, Cause::Geometry);
        s.note(1, 0, Cause::Bind);
        s.note(1, 1, Cause::Bind);
        s.note(2, 1, Cause::Bind);
        let (q, lost) = s.take().unwrap();
        assert_eq!((q.used, lost), (4, 0));
        assert_eq!(
            q.entries[0],
            Some(Refusal {
                begun: 1,
                presented: 0,
                cause: Cause::Geometry,
                count: 2
            })
        );
        assert!(s.take().is_none());
    }
    #[test]
    fn c21_never_blocks_or_fabricates_on_contention() {
        let s = Sample::new();
        let held = s.ledger.lock().unwrap();
        s.note(1, 0, Cause::Bind);
        assert!(s.take().is_none());
        drop(held);
        for n in 0..N + 3 {
            s.note(n as u64, 0, Cause::Inputs);
        }
        let (q, lost) = s.take().unwrap();
        assert_eq!((q.used, lost), (N, 4));
        assert!(s.take().is_none());
    }
    #[test]
    fn c21_multi_producer_accounting() {
        let s = Sample::new();
        std::thread::scope(|scope| {
            for j in 0..4 {
                let s = &s;
                scope.spawn(move || {
                    for i in 0..512 {
                        s.note(i, j, Cause::Geometry);
                    }
                });
            }
        });
        let (q, lost) = s.take().unwrap();
        assert_eq!(
            q.entries.iter().flatten().map(|r| r.count).sum::<u64>() + lost,
            2048
        );
    }
}

#[cfg(test)]
mod tests27 {
    use super::*;
    #[test]fn indexed_accounting_is_separate(){
        assert_eq!(Site::plain(false),Site::Other);
        assert_eq!(Site::plain(true),Site::Mesh);
        assert!(destination(Site::Other).is_none());
        let index=destination(Site::Indexed).unwrap();
        let mesh=destination(Site::Mesh).unwrap();
        assert!(!std::ptr::eq(index,mesh));
        assert_eq!(Cause::lookup(2),Cause::Variant);
        assert_eq!(Cause::lookup(3),Cause::Geometry);
        let sample=Sample::new();
        for _ in 0..8{sample.note(9,8,Cause::Variant)}
        sample.note(9,8,Cause::Unsupported);
        let (q,lost)=sample.take().unwrap();
        assert_eq!((q.used,lost,q.entries[0].unwrap().count),(2,0,8));
    }
}
