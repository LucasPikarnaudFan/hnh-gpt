//! Single-destination upload planning and optional aggregate timings.
//! The sole change in the plan is how surviving ranges are found. D3D
//! still sees the same sequence of disjoint source/destination regions.
use super::{CopySpan, copy_stream::Upload};
use std::collections::BinaryHeap;
use std::sync::{Mutex, OnceLock};
use std::time::Instant;

pub(super) fn fast() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| std::env::var("HNH_GPT_199_PLAN").as_deref() == Ok("1"))
}

pub(super) fn single(n: usize, item: impl Fn(usize) -> Upload) -> Option<Vec<CopySpan>> {
    if !(32..=65536).contains(&n) {
        return None;
    }
    let first = item(0);
    if first.class != super::CopyClass::Heap as usize {
        return None;
    }
    let mut order = Vec::with_capacity(n);
    for copy in 0..n {
        let u = item(copy);
        if u.to != first.to || u.class != first.class {
            return None;
        }
        if u.len == 0 {
            continue;
        }
        order.push(CopySpan {
            copy,
            from: u.at,
            to: u.at.checked_add(u.len)?,
        });
    }
    order.sort_unstable_by_key(|s| (s.from, s.copy));
    if order.windows(2).all(|s| s[0].to <= s[1].from) {
        return Some(order);
    }
    let mut out: Vec<CopySpan> = Vec::with_capacity(order.len());
    let mut active = BinaryHeap::<(usize, u64)>::new();
    let mut i = 0;
    while i < order.len() {
        let mut at = order[i].from;
        // A singleton run cannot overwrite or be overwritten.
        if i + 1 == order.len() || order[i].to <= order[i + 1].from {
            out.push(order[i]);
            i += 1;
            continue;
        }
        loop {
            while i < order.len() && order[i].from <= at {
                active.push((order[i].copy, order[i].to));
                i += 1;
            }
            while active.peek().is_some_and(|&(_, end)| end <= at) {
                active.pop();
            }
            let Some(&(copy, end)) = active.peek() else {
                break;
            };
            let to = order.get(i).map_or(end, |next| end.min(next.from));
            if let Some(last) = out.last_mut()
                && last.copy == copy
                && last.to == at
            {
                last.to = to;
            } else {
                out.push(CopySpan { copy, from: at, to });
            }
            at = to;
            if at == end && active.len() == 1 {
                active.pop();
                break;
            }
        }
        debug_assert!(active.is_empty());
    }
    Some(out)
}
static TOTAL: Mutex<[u64; 9]> = Mutex::new([0; 9]);
fn profile() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| std::env::var("HNH_GPT_199_METRICS").as_deref() == Ok("1"))
}
pub(super) struct Measure {
    start: Instant,
    t: Instant,
    data: [u64; 9],
}
impl Measure {
    pub(super) fn start(n: usize, heap: bool) -> Option<Self> {
        if !heap || !profile() {
            return None;
        }
        let t = Instant::now();
        Some(Self {
            start: t,
            t,
            data: [1, n as u64, 0, 0, 0, 0, 0, 0, 0],
        })
    }
    pub(super) fn part(&mut self, phase: usize) {
        let now = Instant::now();
        self.data[phase] += now.duration_since(self.t).as_nanos() as u64;
        self.t = now;
    }
    pub(super) fn done(mut self, count: u64, bytes: u64, scatter: bool) {
        self.data[2] = count;
        self.data[3] = bytes;
        self.data[4] = u64::from(scatter);
        self.data[8] = self.start.elapsed().as_nanos() as u64;
        let mut total = TOTAL.lock().unwrap_or_else(|e| e.into_inner());
        for (v, w) in total.iter_mut().zip(self.data) {
            *v += w
        }
    }
}
pub(super) fn report() {
    if profile() {
        let v = std::mem::take(&mut *TOTAL.lock().unwrap_or_else(|e| e.into_inner()));
        tracing::info!(
            "hnh gpt199 copies fast={} metrics={:?}",
            u32::from(fast()),
            v
        );
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    fn make(v: (usize, u64, u64)) -> Upload {
        Upload {
            to: v.0,
            from: 7,
            at: v.1,
            offset: 0,
            len: v.2,
            class: 0,
        }
    }
    fn check(data: &[(usize, u64, u64)]) {
        let got = single(data.len(), |i| make(data[i])).unwrap();
        let old = super::super::copy_spans(data.iter().copied());
        assert_eq!(got.len(), old.len());
        let mut naive = [usize::MAX; 8192];
        for (i, &(_, at, n)) in data.iter().enumerate() {
            naive[at as usize..(at + n) as usize].fill(i)
        }
        let mut actual = [usize::MAX; 8192];
        for (a, b) in got.iter().zip(&old) {
            assert_eq!((a.copy, a.from, a.to), (b.copy, b.from, b.to));
            let out = &mut actual[a.from as usize..a.to as usize];
            assert!(out.iter().all(|v| *v == usize::MAX));
            out.fill(a.copy);
        }
        assert!(actual == naive);
    }
    #[test]
    fn exact_overlap_equal_starts_holes_and_empty() {
        check(&[(1, 12, 40); 127]);
        check(&[(0, 1, 0); 55]);
        let mut mixed: Vec<_> = (0..60).rev().map(|i| (2, i * 10, 8)).collect();
        mixed.extend([
            (2, 0, 15),
            (2, 0, 15),
            (2, 20, 512),
            (2, 25, 10),
            (2, 20, 15),
            (2, 379, 2),
            (2, 455, 6),
        ]);
        check(&mixed);
        check(&(0..900).rev().map(|i| (0, i * 8, 8)).collect::<Vec<_>>());
    }
    #[test]
    fn mixed_or_unsupported_returns_none() {
        assert!(single(24, |_| make((1, 1, 2))).is_none());
        assert!(single(60, |i| make((i / 30, 1, 2))).is_none());
        assert!(single(200, |_| make((1, u64::MAX, 1))).is_none());
        assert!(
            single(128, |i| {
                let mut u = make((1, 100, 2));
                u.class = usize::from(i == 127);
                u
            })
            .is_none()
        );
        assert!(single(65537, |_| panic!()).is_none());
    }
    #[test]
    fn compare_generated_plans() {
        let mut seed = 7u32;
        let mut r = || {
            seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
            (seed >> 8) as u64
        };
        for n in [32, 43, 117, 512, 1024, 3250] {
            for j in 0..30 {
                let spans: Vec<_> = (0..n).map(|_| (3, r() % 7950, r() % (4 + j * 7))).collect();
                check(&spans);
            }
        }
    }
}
