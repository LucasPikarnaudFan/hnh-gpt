//! Negative membership index for return destinations. Only the owner of the
//! original KEPT table can mutate it, under the same exclusive guard.
//! A nonzero slot is NEVER sufficient to identify a resource or an alias.
const N: usize = 2048;

pub(super) struct Index(Option<Box<[u8; N]>>);
impl Default for Index {
    fn default() -> Self {
        let on = std::env::var("HNH_GPT_1930_RETURN").as_deref() == Ok("1")
            && crate::c29_flow::active("RETURN");
        tracing::info!("hnh c30 return enabled={}", on);
        Self(on.then(|| Box::new([0; N])))
    }
}

#[inline(always)]
fn slot(resource: usize) -> usize {
    ((resource as u64).wrapping_mul(0x9e37_79b9_7f4a_7c15) >> (64 - N.ilog2())) as usize
}

impl Index {
    pub(super) fn insert(&mut self, resource: usize) {
        if let Some(bins) = self.0.as_mut() {
            let count = &mut bins[slot(resource)];
            *count = count.saturating_add(1);
        }
    }

    pub(super) fn erase(&mut self, resource: usize, empty: bool) {
        if let Some(bins) = self.0.as_mut() {
            let count = &mut bins[slot(resource)];
            if *count == u8::MAX {
                // Saturation is sticky until all destinations have left.
                // This may cost an extra lookup, never a missing copy.
                if empty {
                    bins.fill(0);
                }
            } else {
                debug_assert_ne!(*count, 0);
                *count = count.saturating_sub(1);
            }
        }
    }

    #[inline]
    pub(super) fn filter(&self) -> Option<Filter<'_>> {
        self.0.as_deref().map(Filter)
    }
}

#[derive(Clone, Copy)]
pub(super) struct Filter<'a>(&'a [u8; N]);
impl Filter<'_> {
    #[inline(always)]
    pub(super) fn possible(self, resource: usize) -> bool {
        self.0[slot(resource)] != 0
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{collections::HashMap, sync::Arc};
    fn fresh() -> Index {
        Index(Some(Box::new([0; N])))
    }

    #[test]
    fn c30_return_saturation_cannot_hide_a_live_destination() {
        let mut ix = fresh();
        let hits: Vec<_> = (0..).filter(|k| slot(*k) == slot(0)).take(304).collect();
        for &k in &hits {
            ix.insert(k);
        }
        for (i, &k) in hits.iter().enumerate() {
            assert!(ix.filter().unwrap().possible(k));
            ix.erase(k, i + 1 == hits.len());
        }
        assert!(!ix.filter().unwrap().possible(0));
        assert!(Index(None).filter().is_none());
    }

    #[test]
    fn c30_return_churn_same_order_same_sources_same_counts() {
        let mut ix = fresh();
        let mut table = HashMap::new();
        let dsts: Vec<_> = (0..23).map(Arc::new).collect();
        let srcs: Vec<_> = (0..320).map(Arc::new).collect();
        let mut seed = 43_u64;
        let mut next = || {
            seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1);
            (seed >> 32) as usize
        };
        for _ in 0..300 {
            for _ in 0..80 {
                let key = (next() % 500) << 12;
                if next() % 3 == 0 {
                    if table.remove(&key).is_some() {
                        ix.erase(key, table.is_empty());
                    }
                } else if table
                    .insert(key, dsts[next() % dsts.len()].clone())
                    .is_none()
                {
                    ix.insert(key);
                }
            }
            let filt = ix.filter().unwrap();
            assert!(table.keys().all(|&k| filt.possible(k)));
            let mut reference = super::super::c29_return::Batch::new(&table);
            let mut trial = super::super::c29_return::Batch::new(&table);
            let mut skipped = 0;
            for src in &srcs {
                let key = (next() % 720) << 12;
                reference.visit(key, src);
                if filt.possible(key) {
                    trial.visit(key, src);
                } else {
                    skipped += 1;
                }
            }
            let (a, x, _) = reference.finish();
            let (b, y, avoided) = trial.finish();
            assert_eq!(a, b);
            assert_eq!(x, y + skipped);
            assert!(avoided + skipped <= x);
        }
    }
}
