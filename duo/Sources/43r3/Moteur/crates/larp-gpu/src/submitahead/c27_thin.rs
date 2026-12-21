//! Off by default. Per-ticket wall time of translation performed by the FIFO consumer.
//! A present only sees intervals inside its own wait on tickets still outstanding.
//! No address, worker ID or proprietary command contents. Lost data is reported.
use std::{cell::RefCell, sync::{Mutex,OnceLock,atomic::{AtomicU64,Ordering::Relaxed}},time::Instant};

#[inline]
pub(crate) fn enabled() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| std::env::var("LARP_HNH_C27_THIN").as_deref()==Ok("1"))
}
fn us(t:Instant)->u64 {
    static ORIGIN: OnceLock<Instant> = OnceLock::new();
    1 + t.saturating_duration_since(*ORIGIN.get_or_init(||t)).as_micros() as u64
}
static ACTIVE:AtomicU64=AtomicU64::new(0);
static THREADS:AtomicU64=AtomicU64::new(0);
static LAST_FREE:AtomicU64=AtomicU64::new(0);
pub(crate) fn registered(){ if enabled(){ THREADS.fetch_add(1,Relaxed); } }
pub(crate) fn translating(active:bool){
    if enabled(){
        if active { ACTIVE.fetch_add(1,Relaxed); }
        else { LAST_FREE.store(us(Instant::now()),Relaxed); ACTIVE.fetch_sub(1,Relaxed); }
    }
}
pub(crate) fn queued(stamp:&AtomicU64){
    if enabled(){stamp.store(us(Instant::now()),Relaxed);}
}
const SLOTS:usize=128;
const SPANS:usize=12;
#[derive(Clone,Copy,Default)]
struct Span { start:u64,end:u64,kind:u8 }
#[derive(Clone,Copy,Default)]
struct Sample {
    id:u64, delay:u64, pending:u64, count:usize, spans:[Span;SPANS],
    close_us:u64, pruned_slots:u64, skipped_promotions:u64,
    ready_peak:u64, idle_at_peak:u64, last_free_age:u64, timed_out:u64,
    deps:u64, threads:u64, peak_us:u64,
}
impl Sample {
    fn push(&mut self, kind:u8, start:u64, end:u64){
        if let Some(slot)=self.spans.get_mut(self.count){*slot=Span{start,end,kind};}
        self.count+=1;
    }
}
thread_local! { static CURRENT:RefCell<Sample>=RefCell::new(Sample::default()); }
static RING:Mutex<[Option<Sample>;SLOTS]>=Mutex::new([None;SLOTS]);
static LOST:AtomicU64=AtomicU64::new(0);
pub(super) fn begin(id:u64,delay:u64) {
    CURRENT.with(|x|*x.borrow_mut()=Sample{id,delay,threads:THREADS.load(Relaxed),..Default::default()});
}
pub(super) fn end(){
    let s=CURRENT.with(|x|std::mem::take(&mut *x.borrow_mut()));
    if let Ok(mut ring)=RING.try_lock(){ring[s.id as usize%SLOTS]=Some(s);}
    else {LOST.fetch_add(1,Relaxed);}
}
pub(crate) fn pending(n:usize, left:usize, closed_us:u64){
    // Producer wall time belongs to the ticket. It is not a consumer span
    // and must never be added to the measured drain overlap.
    CURRENT.with(|x|{
        let mut s=x.borrow_mut();
        s.pending+=n as u64;
        s.close_us+=closed_us;
        s.pruned_slots+=n.saturating_sub(left) as u64;
        s.skipped_promotions+=u64::from(n!=0 && left==0);
    });
}
pub(crate) fn claim(start:Instant,first:bool,ready:u64){
    let end=us(Instant::now());let start=us(start);
    CURRENT.with(|x|{
        let mut s=x.borrow_mut();
        s.push(if first {0}else{1},start,end);
        if ready>0 {s.ready_peak=s.ready_peak.max(start.saturating_sub(ready));}
    });
}
pub(crate) fn dependency(start:Instant, pending:usize, signalled:bool){
    let end=us(Instant::now());let start=us(start);
    CURRENT.with(|x|{
        let mut s=x.borrow_mut();
        s.push(2,start,end);s.deps=s.deps.max(pending as u64);
        s.timed_out+=u64::from(!signalled);
    });
}
pub(crate) fn snapshot(){
    let now=us(Instant::now());
    CURRENT.with(|x|{
        let mut s=x.borrow_mut();
        s.idle_at_peak=s.threads.saturating_sub(ACTIVE.load(Relaxed));
        let free=LAST_FREE.load(Relaxed);
        s.last_free_age=if free==0 {u64::MAX}else{now.saturating_sub(free)};
    });
}
#[derive(Default)]
struct Totals {
    missing:u64,truncated:u64,peak:Sample,total:[u64;3],overlap:[u64;3],counts:[u64;3],
    close_us:u64, pruned_slots:u64, skipped_promotions:u64,
    pending:u64,timed_out:u64,deps:u64,delay:u64,ready:u64,
}
impl Totals {
    fn add(&mut self,s:Sample,from:u64,to:u64) {
        self.truncated+=s.count.saturating_sub(SPANS) as u64;
        self.pending+=s.pending;
        self.close_us+=s.close_us;
        self.pruned_slots+=s.pruned_slots;
        self.skipped_promotions+=s.skipped_promotions;
        self.timed_out+=s.timed_out;
        self.deps=self.deps.max(s.deps);
        self.delay=self.delay.max(s.delay);
        self.ready=self.ready.max(s.ready_peak);
        for span in s.spans.iter().take(s.count) {
            let k=span.kind as usize;
            self.counts[k]+=1;
            self.total[k]+=span.end.saturating_sub(span.start);
            let d=span.end.min(to).saturating_sub(span.start.max(from));
            self.overlap[k]+=d;
            if d>self.peak.peak_us {self.peak=Sample{peak_us:d,..s};}
        }
    }
}
pub(super) fn report(first:u64,last:u64,began:Instant,ended:Instant){
    let from=us(began);
    let to=us(ended);
    let frame=crate::queue::presented();
    let mut m=Totals::default();
    if let Ok(ring)=RING.try_lock(){
        for t in first..=last {
            match ring[t as usize%SLOTS] {
                Some(s) if s.id==t=>m.add(s,from,to),
                _=>m.missing+=1,
            }
        }
    } else { m.missing=last.saturating_sub(first)+1; }
    let lost=LOST.load(Relaxed);
    tracing::info!("hnh c27 thin frame={} first={} last={} from_us={} drain_us={} calls={:?} task_us={:?} drain_overlap_us={:?} pending={} deps_max={} timeouts={} max_delay_us={} ready_max_us={} peak_ticket={} peak_us={} workers={} outside_slice={} last_free_age_us={} missing={} truncated={} dropped_total={} producer_close_us={} c29_pruned_slots={} c29_skipped_promotions={}",
        frame,first,last,from,to.saturating_sub(from),m.counts,m.total,m.overlap,m.pending,m.deps,m.timed_out,m.delay,m.ready,
        m.peak.id,m.peak.peak_us,m.peak.threads,m.peak.idle_at_peak,m.peak.last_free_age,m.missing,m.truncated,lost,
        m.close_us,m.pruned_slots,m.skipped_promotions);
}
#[cfg(test)]
mod tests{
    use super::*;
    #[test] fn c29_producer_and_pruning_are_not_consumer_work(){
        begin(147,50);
        pending(3,0,200);
        pending(4,3,100);
        pending(0,0,50);
        let s=CURRENT.with(|x|std::mem::take(&mut *x.borrow_mut()));
        let mut m=Totals::default();m.add(s,0,999);
        assert_eq!((m.pending,m.close_us,m.pruned_slots,m.skipped_promotions),(7,350,4,1));
        assert_eq!(m.total,[0;3]);
        assert_eq!(m.overlap,[0;3]);
    }
    #[test] fn overlap_only_with_actual_drain(){
        let mut s=Sample{id:42,..Default::default()};
        s.push(0,10,20);s.push(1,20,40);s.push(2,50,80);
        let mut m=Totals::default();m.add(s,30,70);
        assert_eq!(m.total,[10,20,30]);assert_eq!(m.overlap,[0,10,20]);
        assert_eq!((m.peak.id,m.peak.peak_us),(42,20));
    }
    #[test] fn bounded_and_truncation_visible(){
        let mut s=Sample::default();
        for i in 0..15 {s.push(2,2*i,2*i+1);}
        let mut m=Totals::default();m.add(s,0,100);
        assert_eq!(m.truncated,3);assert_eq!(m.counts,[0,0,12]);
    }
}

// Clock shared with the drain intervals. A zero ticket explicitly means unavailable.
pub(crate) fn prep_window(start:Instant,end:Instant)->(u64,u64,u64){
    let ticket=if enabled(){CURRENT.with(|v|v.borrow().id)}else{0};
    let ticket = if ticket != 0 { ticket } else { crate::c23_chain::ticket() };
    (ticket,us(start),us(end))
}
