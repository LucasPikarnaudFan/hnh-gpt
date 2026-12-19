//! Same cut, same stripe, same byte transfer. The direct stamp only increases.
//! An already sufficient mark needs no new atomic read-modify-write.
//! No decision here grants a write or replaces the actual payload or SFENCE.
use std::sync::{OnceLock,atomic::{AtomicU64,Ordering::Relaxed}};

#[inline]
pub(super) fn enabled() -> bool {
    static FAST: OnceLock<bool> = OnceLock::new();
    *FAST.get_or_init(|| {
        let v = std::env::var("LARP_HNH_C29_FEED").as_deref() == Ok("1");
        #[cfg(not(test))]
        tracing::info!("hnh c29 feed enabled={}",v);
        v
    })
}

#[inline]
pub(super) fn advance(mark: &AtomicU64, next: u64) -> bool {
    // Writers retain the feed lock. Even on a stale read a concurrent
    // monotone change can only induce another fetch_max, never a regression.
    if mark.load(Relaxed) < next {
        mark.fetch_max(next, Relaxed);
        return true;
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn c29_feed_reference_and_repeats() {
        let mut state = 0xabcdef012345u64;
        let fast: [AtomicU64; 32] = [const { AtomicU64::new(0) }; 32];
        let reference: [AtomicU64; 32] = [const { AtomicU64::new(0) }; 32];
        let mut issued = 0;
        for i in 0..65536 {
            state = state.wrapping_mul(6364136223846793005).wrapping_add(1);
            let j = ((state>>32) % 32) as usize;
            let next = if i%31==0 { i/512 } else { i/256+1 };
            issued += advance(&fast[j],next) as u64;
            reference[j].fetch_max(next,Relaxed);
            assert_eq!(fast[j].load(Relaxed),reference[j].load(Relaxed));
        }
        assert!((1..=8192).contains(&issued));
        assert!(advance(&fast[0],u64::MAX));
        assert!(!advance(&fast[0],u64::MAX));
        assert!(!advance(&fast[0],0));
    }
    #[test]
    fn c29_feed_concurrent_monotone() {
        let m = AtomicU64::new(0);
        std::thread::scope(|s| {
            for id in 0..4 {
                let v=&m;
                s.spawn(move || {
                    for i in 0..2048 {
                        advance(v, 4*i+id);
                        advance(v, i);
                    }
                });
            }
        });
        assert_eq!(m.load(Relaxed),8191);
    }
    #[test]
    fn c29_feed_crossing_does_not_skip_second_stripe() {
        use super::super::{Marks,SPAN,Verdict};
        let m=Marks::new(2*SPAN);
        m.sent([(0,2*SPAN as u64)].into_iter(),1);
        m.wrote(0,1,1);
        m.wrote(SPAN-1,SPAN+1,1);
        for i in [0,SPAN] {
            assert_eq!(m.check(i,i+1,1,2),Verdict::InFlight);
            assert_eq!(m.check(i,i+1,2,2),Verdict::InPlace);
        }
        m.queued(SPAN,SPAN+2);
        assert_eq!(m.check(0,SPAN+1,2,2),Verdict::CopyPending);
        assert_eq!(m.check(0,SPAN,2,2),Verdict::InPlace);
    }
}
