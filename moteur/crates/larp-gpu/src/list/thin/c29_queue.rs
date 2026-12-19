//! Negative lookup filter for a single READY critical section. No queue
//! mutation except removal is possible through this exclusive borrow.
use std::{collections::VecDeque, sync::Arc};

const OTHERS: &[&str] = &[
    "LARP_HNH_C29_PSO",
    "LARP_HNH_C29_THIN",
    "LARP_HNH_C29_MEMORY",
    "LARP_HNH_C29_FEED",
    "LARP_HNH_C29_IO",
    "LARP_HNH_C29_PREP",
    "LARP_HNH_C29_CACHE",
    "LARP_HNH_C29_PIPE",
    "LARP_HNH_C29_INDEX",
    "LARP_HNH_C29_STREAM", "LARP_HNH_C29_UPLOAD", "LARP_HNH_C29_RETURN", "LARP_HNH_C29_STORAGE", "LARP_HNH_C29_DISPATCH", "LARP_HNH_C29_FLOW", 
    "LARP_HNH_C27_THIN_DRAIN",
    "LARP_HNH_C27_DRAIN",
    "LARP_HNH_C27_BOUND",
    "LARP_HNH_C27_PARTS",
    "LARP_HNH_C27_OWNER_FILTER",
];

pub(super) fn allowed(mut value: impl FnMut(&str) -> Option<String>) -> bool {
    value("LARP_HNH_C29_QUEUE").as_deref() == Some("1")
        && value("LARP_HNH_C26_SUBMIT").as_deref() == Some("cpu")
        && matches!(value("LARP_HNH_C27_CPU_MASK").as_deref(), None | Some("63"))
        && OTHERS
            .iter()
            .all(|k| matches!(value(k).as_deref(), None | Some("0" | "off" | "")))
}

#[inline]
fn bucket<T>(v: &Arc<T>) -> (usize, u64) {
    // Fold allocator stride. A collision can only trigger a direct search.
    let p = Arc::as_ptr(v).addr() as u64;
    let x = (p.wrapping_mul(0x9e37_79b9_7f4a_7c15) >> 56) as usize;
    ((x >> 6) & 3, 1u64 << (x & 63))
}

pub(super) struct Scan<'a, T> {
    queue: &'a mut VecDeque<Arc<T>>,
    bits: [u64; 4],
    state: u8,
}

const DIRECT: u8 = 0;
const WATCH: u8 = 1;
const MISSED: u8 = 2;
const FILTER: u8 = 3;

#[inline]
pub(super) fn eligible(len: usize, tasks: usize) -> bool {
    tasks >= 12 && len >= 16
}

impl<'a, T> Scan<'a, T> {
    #[inline]
    pub(super) fn new(queue: &'a mut VecDeque<Arc<T>>, tasks: usize, enabled: bool) -> Self {
        let state = if enabled && eligible(queue.len(), tasks) {
            WATCH
        } else {
            DIRECT
        };
        Self {
            queue,
            bits: [0; 4],
            state,
        }
    }

    #[inline]
    pub(super) fn take(&mut self, rec: &Arc<T>) -> Option<Arc<T>> {
        if self.state == FILTER {
            let (i, bit) = bucket(rec);
            if self.bits[i] & bit == 0 {
                return None;
            }
        }
        if let Some(pos) = self.queue.iter().position(|v| Arc::ptr_eq(v, rec)) {
            return self.queue.remove(pos);
        }
        if self.state == WATCH {
            self.state = MISSED;
        } else if self.state == MISSED && self.queue.len() >= 16 {
            // Build only after two misses in a substantial batch. Removed
            // items may leave bits behind, so a positive is never sufficient.
            self.index();
        }
        None
    }

    #[inline(never)]
    fn index(&mut self) {
        for v in self.queue.iter() {
            let (i, bit) = bucket(v);
            self.bits[i] |= bit;
        }
        self.state = FILTER;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn c29_queue_conflicts_and_missing_flags_fall_back() {
        let enabled = |k: &str, v: &str| {
            allowed(|key| match key {
                t if t == k => Some(v.to_owned()),
                "LARP_HNH_C29_QUEUE" => Some("1".into()),
                "LARP_HNH_C26_SUBMIT" => Some("cpu".into()),
                _ => None,
            })
        };
        assert!(!allowed(|_| None));
        assert!(enabled("", ""));
        assert!(!enabled("LARP_HNH_C29_QUEUE", "0"));
        assert!(!enabled("LARP_HNH_C26_SUBMIT", "auto"));
        assert!(!enabled("LARP_HNH_C27_CPU_MASK", "3"));
        for k in OTHERS {
            assert!(!enabled(k, "1"));
        }
        assert!(!enabled("LARP_HNH_C27_DRAIN", "filtre"));
    }

    #[test]
    fn c29_queue_handles_ties_collisions_and_wrap() {
        let ids: Vec<_> = (0..525).map(Arc::new).collect();
        for n in [0, 1, 7, 11, 12, 16, 32, 63, 128, 513] {
            for turn in 0..16 {
                let mut initial = VecDeque::with_capacity(n);
                for i in 0..n {
                    initial.push_back(ids[(i * 3 + turn) % 97].clone());
                }
                if n > 0 {
                    initial.rotate_left(turn % n);
                }
                let mut direct = initial.clone();
                let mut filtered = initial;
                let mut scan = Scan::new(&mut filtered, 48, true);
                for i in 0..512 {
                    let needle = &ids[if i < 2 {
                        523 + i
                    } else {
                        (i * 37 + turn) % 169
                    }];
                    let expected = direct
                        .iter()
                        .position(|v| Arc::ptr_eq(v, needle))
                        .and_then(|i| direct.remove(i));
                    let got = scan.take(needle);
                    assert_eq!(
                        got.as_ref().map(Arc::as_ptr),
                        expected.as_ref().map(Arc::as_ptr)
                    );
                    if i == 1 && n >= 16 {
                        assert_eq!(scan.state, FILTER);
                        // Force every probe to collide in half the runs.
                        if turn % 2 == 1 {
                            scan.bits = [u64::MAX; 4];
                        }
                    }
                }
                assert!(
                    direct
                        .iter()
                        .map(Arc::as_ptr)
                        .eq(filtered.iter().map(Arc::as_ptr))
                );
            }
        }
    }

    #[test]
    fn c29_queue_no_build_when_tiny_or_straight_hits() {
        let source: Vec<_> = (0..32).map(Arc::new).collect();
        for (len, tasks, on) in [(7, 24, true), (32, 7, true), (32, 20, false)] {
            let mut queue = source[..len].iter().cloned().collect();
            let mut scan = Scan::new(&mut queue, tasks, on);
            for _ in 0..10 {
                assert!(scan.take(&Arc::new(0)).is_none());
            }
            assert_eq!(scan.state, DIRECT);
        }
        let mut queue = source.iter().cloned().collect();
        let mut scan = Scan::new(&mut queue, 32, true);
        for id in &source {
            assert!(Arc::ptr_eq(&scan.take(id).unwrap(), id));
        }
        assert_eq!(scan.state, WATCH);
    }
}
