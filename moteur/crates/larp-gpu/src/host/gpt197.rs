//! Optional sample of CPU-side submission intervals. No fences, waits,
//! per-command hooks, resource contents or addresses leave the submission.
use crate::submitzones::Place;
use std::sync::{Mutex, OnceLock};
use std::time::Instant;
const N: usize = Place::Sync as usize + 1 + 6;
#[derive(Default)]
struct Sum {
    all: u64,
    count: u64,
    lists: u64,
    time: [u64; N],
}
static TOTAL: Mutex<Sum> = Mutex::new(Sum {
    all: 0,
    count: 0,
    lists: 0,
    time: [0; N],
});
static STEP: OnceLock<u32> = OnceLock::new();
fn frequency() -> u32 {
    *STEP.get_or_init(|| {
        std::env::var("HNH_GPT_197_STAGES")
            .ok()
            .and_then(|v| v.parse().ok())
            .unwrap_or(0u32)
            .min(1024)
    })
}
thread_local! {static TICK:std::cell::Cell<u32>=const{std::cell::Cell::new(0x5EED197)};}
pub(super) struct Sample {
    prep_only:bool,
    time: [u64; N],
    from: Instant,
    index: usize,
    lists: u64,
}
impl Sample {
    #[inline]
    pub(super) fn begin(lists: usize) -> Option<Self> {
        let n = frequency();
        if n == 0 {
            return None;
        }
        let yes = TICK.with(|t| {
            let x = t.get().wrapping_mul(1664525).wrapping_add(1013904223);
            t.set(x);
            (x >> 8) % n == 0
        });
        if !yes {
            return None;
        }
        Some(Self {
            prep_only:false,
            time: [0; N],
            from: Instant::now(),
            index: Place::Lock as usize,
            lists: lists as u64,
        })
    }
    #[inline]
    pub(super) fn advance(&mut self, place: Place) {
        if self.index!=N { self.cut(Instant::now(), place as usize); }
    }
    #[inline]
    pub(super) fn detail(&mut self, stage: usize) {
        self.cut(Instant::now(), Place::Sync as usize + 1 + stage)
    }
    fn cut(&mut self, now: Instant, index: usize) {
        if self.index==N {return;}
        self.time[self.index] += now.saturating_duration_since(self.from).as_nanos() as u64;
        self.from = now;
        self.index = index;
    }
}
impl Drop for Sample {
    fn drop(&mut self) {
        if self.prep_only{return;}
        self.advance(Place::Lock);
        let mut sum = TOTAL.lock().unwrap_or_else(|e| e.into_inner());
        sum.count += 1;
        sum.lists += self.lists;
        for (i, &ns) in self.time.iter().enumerate() {
            sum.time[i] += ns;
            sum.all += ns;
        }
    }
}
pub(super) fn line() {
    if frequency() == 0 {
        return;
    }
    let s = std::mem::take(&mut *TOTAL.lock().unwrap_or_else(|e| e.into_inner()));
    if s.count > 0 {
        tracing::info!(
            "hnh gpt197 stages samples={} lists={} ns={} stages={:?}",
            s.count,
            s.lists,
            s.all,
            s.time
        );
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn gpt197_conserves_time_when_stages_recur() {
        let t = Instant::now();
        let mut s = std::mem::ManuallyDrop::new(Sample {
            prep_only:false,
            time: [0; N],
            from: t,
            index: 0,
            lists: 1,
        });
        for (n, next) in [(1, 6), (4, 7), (9, 6), (15, 10)] {
            s.cut(t + std::time::Duration::from_nanos(n), next)
        }
        assert_eq!(s.time.iter().sum::<u64>(), 15);
        assert_eq!(s.time[6], 9);
        assert_eq!(s.time[7], 5);
    }
}
pub(super) fn pool() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| std::env::var("HNH_GPT_197_POOL").as_deref() == Ok("1"))
}

// C27 laboratory only. Legacy stage sampling and this probe are exclusive.
// Eligible = title work on the asynchronous path. Never trace own/sync copies.
fn probe_rate(value: Option<&str>, legacy: u32) -> u32 {
    if legacy != 0 {return 0}
    match value {
        Some(s) if (1..=4).contains(&s.len()) && s.bytes().all(|c|c.is_ascii_digit()) =>
            s.parse::<u32>().ok().filter(|n|(1..=1024).contains(n)).unwrap_or(0),
        _=>0,
    }
}
pub(super) fn choose_prep() -> bool {
    static RATE: OnceLock<u32> = OnceLock::new();
    let rate=*RATE.get_or_init(|| {
        let v=std::env::var("LARP_HNH_C27_PREP").ok();
        let n=probe_rate(v.as_deref(),frequency());
        if v.is_some() {
            tracing::info!("hnh c27 prep sampling rate={} legacy={}",n,frequency());
        }
        n
    });
    if rate==0 {return false;}
    TICK.with(|t| {
        let x=t.get().wrapping_mul(1664525).wrapping_add(1013904223);
        t.set(x);
        (x>>8)%rate==0
    })
}
impl Sample {
    pub(super) fn for_prep(lists:usize,from:Instant)->Self{
        Self{time:[0;N],from,index:Place::Begin as usize,lists:lists as u64,prep_only:true}
    }
    pub(super) fn stop_prep(&mut self,prepared:Instant){
        if self.prep_only {self.cut(prepared,N);}
    }
    fn totals(&self,started:Instant,prepared:Instant,settled:std::time::Duration)->Option<(u64,u64,u64)>{
        if !self.prep_only || self.index!=N || self.from!=prepared {return None}
        let elapsed=u64::try_from(prepared.checked_duration_since(started)?.as_nanos()).ok()?;
        let waited=u64::try_from(settled.as_nanos()).ok()?;
        if self.time.iter().try_fold(0u64,|acc,&v| acc.checked_add(v))?!=elapsed {return None}
        Some((elapsed,waited,elapsed.checked_sub(waited)?))
    }
    // Called after the existing submission and signal. No extra queue or fence.
    pub(super) fn record(&self, started:Instant,prepared:Instant,settled:std::time::Duration,
                         submission:u64,queue:usize,fence:u64,net_us:u64){
        if !self.prep_only{return;}
        let Some((elapsed,waited,net))=self.totals(started,prepared,settled).filter(|v|v.2/1000==net_us) else {
            tracing::warn!("hnh c27 prep invalid submission={}",submission);
            return
        };
        let (ticket,from,to)=crate::submitahead::c27_thin::prep_window(started,prepared);
        tracing::info!(
            "hnh c27 prep submission={} queue={} fence={} ticket={} from_us={} to_us={} lists={} elapsed_ns={} settled_ns={} net_ns={} stages_ns={:?}",
            submission,queue,fence,ticket,from,to,self.lists,elapsed,waited,net,self.time);
    }
}
#[cfg(test)]
mod tests_c27_prep {
    use super::*;
    use std::time::Duration as D;
    #[test] fn c27_default_off_and_legacy_wins(){
        for raw in [None,Some("2 "),Some(""),Some("1025"),Some("0"),Some("all"),Some("+3")] {
            assert_eq!(probe_rate(raw,0),0);
        }
        for n in 1..=1024 {
            let input=n.to_string();
            assert_eq!(probe_rate(Some(&input),0),n);
            assert_eq!(probe_rate(Some(&input),1),0);
        }
    }
    #[test] fn c27_recurrent_stages_and_settles_are_not_double_counted(){
        let t=Instant::now();
        let mut s=Sample::for_prep(2,t);
        assert!(s.totals(t,t,D::ZERO).is_none());
        s.cut(t+D::from_nanos(10),Place::Steps as usize);
        s.cut(t+D::from_nanos(99),Place::Preludes as usize);
        s.cut(t+D::from_nanos(109),Place::Steps as usize);
        let done=t+D::from_nanos(220);
        s.stop_prep(done);
        s.advance(Place::Execute);
        s.advance(Place::After);
        assert_eq!(s.time[Place::Steps as usize],200);
        assert_eq!(s.time[Place::Preludes as usize],10);
        assert_eq!(s.totals(t,done,D::from_nanos(130)),Some((220,130,90)));
        assert!(s.totals(t,done,D::from_nanos(221)).is_none());
        assert!(s.totals(t,done+D::from_nanos(1),D::ZERO).is_none());
        s.time[0]=1;
        assert!(s.totals(t,done,D::ZERO).is_none());
    }
    #[test] fn c27_detail_bins_and_timestamps(){
        assert_eq!(N,23);
        let t=Instant::now();
        let mut s=Sample::for_prep(12,t);
        let mut end=t;
        for i in 0..500 {
            end+=D::from_nanos(100);
            s.cut(end,Place::Sync as usize+1+i%6);
        }
        s.stop_prep(end);
        assert_eq!(s.totals(t,end,D::ZERO),Some((50000,0,50000)));
        assert!(s.totals(end+D::from_nanos(1),end,D::ZERO).is_none());
        s.record(t,end,D::ZERO,9,0,7,50);
    }
}
