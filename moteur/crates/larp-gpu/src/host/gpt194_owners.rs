//! Per-plan index. Keep one strong owner per distinct allocation in first-seen
//! order until the entire plan completes. No addresses survive this snapshot.
use super::FastMap;
use std::sync::{Arc, OnceLock};

const LINEAR: usize = 16;

pub(super) fn enabled() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| std::env::var("HNH_GPT_194_OWNERS").as_deref() == Ok("1"))
}

pub(super) struct Owners<T> {
    rows: Vec<(usize, Arc<T>)>,
    by_ptr: Option<FastMap<usize, usize>>,
    index: bool,
}

impl<T> Owners<T> {
    pub(super) fn new(index: bool) -> Self {
        Self { rows: Vec::new(), by_ptr: None, index }
    }
    pub(super) fn retain(&mut self, obj: &Arc<T>) {
        let p = Arc::as_ptr(obj) as usize;
        let n = self.rows.len();
        if self.index && n == LINEAR && self.by_ptr.is_none() {
            let mut table = FastMap::with_capacity_and_hasher(2 * LINEAR, Default::default());
            for (i, (k, _)) in self.rows.iter().enumerate() {
                table.insert(*k, i);
            }
            self.by_ptr = Some(table);
        }
        if let Some(t) = &mut self.by_ptr {
            let std::collections::hash_map::Entry::Vacant(slot) = t.entry(p) else { return };
            slot.insert(n);
        } else if self.rows.iter().any(|r| r.0 == p) {
            return;
        }
        self.rows.push((p, Arc::clone(obj)));
    }
    pub(super) fn get(&self, key: usize) -> Option<Arc<T>> {
        let r = match &self.by_ptr {
            Some(m) => self.rows.get(*m.get(&key)?)?,
            None => self.rows.iter().find(|r| r.0 == key)?,
        };
        Some(Arc::clone(&r.1))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn gpt194_full_equivalence_preserves_arc_lifetime() {
        for n in [0, 1, 15, 16, 17, 64, 513] {
            let v: Vec<_> = (0..n).map(|i| Arc::new(i % 5)).collect();
            for index in [false, true] {
                let mut o = Owners::new(index);
                for i in v.iter().rev().chain(v.iter()).chain(v.iter().step_by(2)) {
                    o.retain(i);
                }
                assert_eq!(o.rows.len(), n);
                assert!(o.get(0).is_none());
                for (i, p) in v.iter().rev().enumerate() {
                    assert!(Arc::ptr_eq(&o.rows[i].1,p));
                    assert_eq!(Arc::strong_count(p), 2);
                    assert!(Arc::ptr_eq(&o.get(Arc::as_ptr(p) as usize).unwrap(), p));
                }
                drop(o);
                assert!(v.iter().all(|p| Arc::strong_count(p) == 1));
            }
        }
    }
    #[test]
    fn gpt194_distinct_handles_same_payload_stay_distinct() {
        let a = Arc::new(0);
        let b = Arc::new(0);
        let mut o = Owners::new(true);
        o.retain(&a);
        o.retain(&b);
        let k = Arc::as_ptr(&b) as usize;
        let weak = Arc::downgrade(&b);
        drop(b);
        assert!(Arc::ptr_eq(&o.get(k).unwrap(), &weak.upgrade().unwrap()));
        drop(o);
        assert!(weak.upgrade().is_none());
    }
}

