//! Physical-memory pressure is independent of the DXGI non-local budget.
//! Sample from the existing second tick only. Do not query the OS on allocations.
use std::sync::{Mutex, OnceLock};
const MIB:u64 = 1 << 20;
#[derive(Default)]
struct State { tight:bool, low:u8, healthy:u8, previous:Option<u64> }

impl State {
    fn sample(&mut self, now:u64, bytes:Option<u64>) -> bool {
        if self.previous.is_some_and(|last| now<last || now-last>4_000) {
            *self=Self::default();
        }
        let Some(free)=bytes else { *self=Self::default(); return false };
        if self.previous.is_some_and(|last| now-last<750) {return self.tight}
        self.previous=Some(now);
        self.low=if free<1024*MIB { self.low.saturating_add(1) } else {0};
        self.healthy=if free>=2048*MIB {self.healthy.saturating_add(1)} else {0};
        if self.low>=3 {self.tight=true;}
        if self.healthy>=5 {self.tight=false;}
        self.tight
    }
}
pub(super) fn poll(allowed:bool,now:u64,query:impl FnOnce()->Option<u64>)->bool {
    static SWITCH:OnceLock<bool>=OnceLock::new();
    if !allowed || !*SWITCH.get_or_init(||std::env::var("HNH_GPT_195_COLD_UPLOAD").as_deref()==Ok("1")) {
        return false;
    }
    static STATE:Mutex<State>=Mutex::new(State {tight:false,low:0,healthy:0,previous:None});
    let free=query();
    STATE.lock().unwrap_or_else(|e|e.into_inner()).sample(now,free)
}
pub(super) fn cold(tight:bool,since:Option<u64>,now:u64)->bool {
    tight && since.is_some_and(|t| now.saturating_sub(t)>=15_000)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn cold_idle_only() {
        assert!(!cold(false,Some(0),100_000));
        assert!(!cold(true,None,100_000));
        assert!(!cold(true,Some(50_000),20_000));
        assert!(!cold(true,Some(1000),15_999));
        assert!(cold(true,Some(1000),16_000));
    }
    #[test] fn repeated_ticks_do_not_create_pressure() {
        let mut s=State::default();
        for t in [0,10,20,30,40,1000,2000,3000] {
            assert!(!s.sample(t, Some(if t==2000 {1024*MIB} else {700*MIB})));
        }
        assert!(!s.sample(4000,Some(900*MIB)));
        assert!(s.sample(5000,Some(1024*MIB-1)));
        for i in 6..10 {assert!(s.sample(i*1000,Some(2048*MIB)));}
        assert!(!s.sample(10000,Some(2048*MIB)));
    }
    #[test] fn unknown_or_stale_sample_fails_open() {
        let mut s=State::default();
        for t in [0,1000,2000] {s.sample(t,Some(300*MIB));}
        assert!(s.tight);
        assert!(s.sample(3000,Some(1500*MIB)));
        assert!(!s.sample(3001,None));
        for t in [4000,5000,6000] {s.sample(t,Some(300*MIB));}
        assert!(s.tight);
        assert!(!s.sample(12000,Some(300*MIB)));
        assert!(!s.sample(9000,Some(300*MIB)));
    }
    #[test] fn no_poll_in_manual_mode(){ assert!(!poll(false,0,||panic!("unexpected memory query"))); }
}

