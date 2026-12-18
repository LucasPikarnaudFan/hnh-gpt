//! Independently padded byte counters for workers in one refresh batch.
//! No global ownership, no sampling or clearing before a completed join.
use std::sync::{OnceLock,atomic::{AtomicU64,AtomicUsize,Ordering::Relaxed}};

pub(super) fn enabled()->bool {
    static SWITCH:OnceLock<bool> = OnceLock::new();
    *SWITCH.get_or_init(||std::env::var("HNH_GPT_195_WIDE").as_deref()==Ok("1"))
}

#[derive(Default)]
#[repr(align(64))]
struct Lane(AtomicU64);

const LANES:usize=8;
#[derive(Default)]
pub(super) struct Bytes([Lane;LANES]);
impl Bytes {
    pub(super) fn lane(&self)->&AtomicU64 {
        // More active threads than lanes is safe. Every lane remains atomic.
        static NEXT:AtomicUsize=AtomicUsize::new(0);
        thread_local! { static LOCAL:usize=NEXT.fetch_add(1,Relaxed)%LANES; }
        &self.0[LOCAL.with(|id|*id)].0
    }
    pub(super) fn total_after_join(&self)->u64 {
        self.0.iter().fold(0u64,|sum,x|sum.wrapping_add(x.0.swap(0,Relaxed)))
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;
    #[test]
    fn gpt195_every_count_including_overflow_and_shared_lanes() {
        let c=Arc::new(Bytes::default());
        for workers in [1,8,19] {
            std::thread::scope(|s| {
                for _ in 0..workers {
                    let copy=Arc::clone(&c);
                    s.spawn(move||{
                        for n in 0..128 { copy.lane().fetch_add(n,Relaxed); }
                    });
                }
            });
            assert_eq!(c.total_after_join(),workers*8128);
            assert_eq!(c.total_after_join(),0);
        }
        c.lane().fetch_add(u64::MAX,Relaxed);
        c.lane().fetch_add(3,Relaxed);
        assert_eq!(c.total_after_join(),2);
    }
    #[test]
    fn gpt195_drain_exactly_once_and_reuse() {
        let mut jobs: Vec<usize>=Vec::with_capacity(4100);
        let old_capacity=jobs.capacity();
        for n in [0,1,2,4,8,32,63,64,127,255,256,257,1023,1024,1025,4099,4100] {
            let hits=Arc::new((0..n).map(|_|AtomicUsize::new(0)).collect::<Vec<_>>());
            jobs.extend(0..n);
            let dst=Arc::clone(&hits);
            crate::shadow::wide_drain195(&mut jobs,move|i|{dst[i].fetch_add(1,Relaxed);});
            assert!(jobs.is_empty());
            assert_eq!(jobs.capacity(),old_capacity);
            assert!(hits.iter().all(|n|n.load(Relaxed)==1));
        }
    }
    #[test]
    fn gpt195_concurrent_drain_joins_after_panic() {
        std::thread::scope(|group|{
            for n in [511,1024,2049,4141] {
                group.spawn(move||{
                    let mut jobs:Vec<usize>=(0..n).collect();
                    let counts=Arc::new(Bytes::default());
                    let dst=counts.clone();
                    let result=std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                        crate::shadow::wide_drain195(&mut jobs,move |i|{
                            dst.lane().fetch_add(1,Relaxed);
                            if i==n/2 {panic!("expected test panic")}
                        });
                    }));
                    assert!(result.is_err());
                    assert!(jobs.is_empty());
                    assert_eq!(counts.total_after_join(),n as u64);
                });
            }
        });
    }
}

