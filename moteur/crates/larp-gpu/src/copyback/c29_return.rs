//! Per-submission GPU-to-CPU texture return plan. The caller pins a
//! read-only destination table for all lists of a single submission.
use std::{collections::HashMap, sync::Arc};

pub(super) struct Batch<'a, K, V> {
    live: &'a HashMap<usize, Arc<K>>,
    work: Vec<(Arc<K>, Arc<V>)>,
    keys: [usize; 64],
    valid: u64,
    visited: u64,
}

impl<'a, K, V> Batch<'a, K, V> {
    pub(super) fn new(live: &'a HashMap<usize, Arc<K>>) -> Self {
        Self {
            live,
            work: Vec::new(),
            keys: [0; 64],
            valid: 0,
            visited: 0,
        }
    }

    /// Called while the list still owns src. No additional locks, no
    /// linear scans and no resource releases in this callback.
    #[inline]
    pub(super) fn visit(&mut self, resource: usize, src: &Arc<V>) {
        self.visited += 1;
        let slot = ((resource as u64).wrapping_mul(0x9e37_79b9_7f4a_7c15) >> 58) as usize;
        let bit = 1u64 << slot;
        if self.valid & bit != 0 && self.keys[slot] == resource {
            // Same map, same destination. As in the original loop, the
            // first observed texture wins even if a later source differs.
            return;
        }
        self.valid |= bit;
        self.keys[slot] = resource;
        if let Some(dst) = self.live.get(&resource) {
            self.work.push((dst.clone(), src.clone()));
        }
    }

    /// Resolve slot collisions and aliases by exact destination identity,
    /// preserving the first source and order. No list mutex is held here.
    pub(super) fn finish(mut self) -> (Vec<(Arc<K>, Arc<V>)>, u64, u64) {
        // Count only avoided temporary source clones. A duplicate that
        // reached work because the key cache missed was actually cloned.
        let avoided = self.visited - self.work.len() as u64;
        let mut kept = 0;
        for i in 0..self.work.len() {
            if !self.work[..kept]
                .iter()
                .any(|(dst, _)| Arc::ptr_eq(dst, &self.work[i].0))
            {
                if kept != i {
                    self.work.swap(kept, i);
                }
                kept += 1;
            }
        }
        self.work.truncate(kept);
        (self.work, self.visited, avoided)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn c29_return_counts_unregistered_and_duplicate_sources() {
        let a = Arc::new(0);
        let b = Arc::new(1);
        let map = HashMap::from([(0, Arc::new(2))]);
        let mut plan = Batch::new(&map);
        plan.visit(usize::MAX, &b);
        plan.visit(0, &a);
        plan.visit(0, &b);
        assert_eq!(Arc::strong_count(&b), 1);
        assert_eq!(Arc::strong_count(&a), 2);
        let (work, candidates, avoided) = plan.finish();
        assert_eq!((work.len(), candidates, avoided), (1, 3, 2));
        assert!(Arc::ptr_eq(&work[0].1, &a));
    }

    #[test]
    fn c29_return_aliases_and_evicted_keys_keep_order() {
        let dst: Vec<_> = (0..41).map(Arc::new).collect();
        let src: Vec<_> = (0..113).map(Arc::new).collect();
        let map: HashMap<_, _> = (0..84).map(|k| (k, dst[k % 41].clone())).collect();
        for stride in [1, 3, 5, 7, 17, 31, 43, 59] {
            for length in [0, 1, 16, 64, 127, 255, 511] {
                let mut expected: Vec<(&Arc<usize>, &Arc<i32>)> = Vec::new();
                let mut plan = Batch::new(&map);
                for i in 0..length {
                    let k = (i * stride) % 103;
                    let v = &src[i % 113];
                    if let Some(d) = map.get(&k)
                        && !expected.iter().any(|(old, _)| Arc::ptr_eq(old, d))
                    {
                        expected.push((d, v));
                    }
                    plan.visit(k, v);
                }
                let (got, candidates, avoided) = plan.finish();
                assert_eq!(candidates, length as u64);
                assert!(avoided + got.len() as u64 <= candidates);
                assert_eq!(got.len(), expected.len());
                for ((d, v), (dd, vv)) in got.iter().zip(expected) {
                    assert!(Arc::ptr_eq(d, dd) && Arc::ptr_eq(v, vv));
                }
            }
        }
    }

    #[test]
    fn c29_return_no_cache_across_generations() {
        let src = Arc::new(1);
        let prior = Arc::new(2);
        let next = Arc::new(2);
        let mut map = HashMap::from([(7, prior.clone())]);
        let mut first = Batch::new(&map);
        first.visit(7, &src);
        let (work, _, _) = first.finish();
        map.insert(7, next.clone());
        let mut second = Batch::new(&map);
        second.visit(7, &src);
        let (work2, _, _) = second.finish();
        assert!(Arc::ptr_eq(&work[0].0, &prior));
        assert!(Arc::ptr_eq(&work2[0].0, &next));
        assert!(!Arc::ptr_eq(&work[0].0, &work2[0].0));
    }
}
