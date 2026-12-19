// SPDX-License-Identifier: GPL-3.0-or-later
//! Refill numeric summaries, never retain a resource, address lookup or live
//! command. An empty set of fields is required on every lease. Keep at most
//! 192 KiB per thread, including the outer vector. One owned lease per call.
use super::Summary;
use std::cell::Cell;
const MAX_BYTES: usize = 192 << 10;
const MAX_LISTS: usize = 256;
thread_local! {
    static CACHE: Cell<Vec<Summary>> = const { Cell::new(Vec::new()) };
}
fn bytes<T>(v: &Vec<T>) -> usize {
    v.capacity().saturating_mul(std::mem::size_of::<T>())
}
pub(super) fn take(count: usize) -> Vec<Summary> {
    let mut list = if count <= MAX_LISTS {
        CACHE.take()
    } else {
        Vec::new()
    };
    list.resize_with(count, Summary::default);
    list
}
pub(super) fn put(mut list: Vec<Summary>) {
    if list.is_empty() || list.capacity() > MAX_LISTS {
        return;
    }
    let mut used = bytes(&list);
    for s in &mut list {
        let cost = bytes(&s.reads)
            .saturating_add(bytes(&s.writes))
            .saturating_add(bytes(&s.title_writes));
        if cost > MAX_BYTES - used {
            *s = Summary::default();
        } else {
            used += cost;
            s.run = false;
            s.weight = 0;
            s.reads.clear();
            s.writes.clear();
            s.title_writes.clear();
        }
    }
    CACHE.set(list);
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn c33_summary_numeric_storage_cleared_even_on_reentry() {
        let mut outer = take(3);
        outer[0].reads.push((31, 7, 9, 1));
        outer[0].writes.push((3, 4, 5));
        outer[0].title_writes.push((5, 7));
        outer[0].run = true;
        outer[0].weight = 77;
        let ptr = outer[0].reads.as_ptr();
        let inner = take(4);
        assert!(inner.iter().all(|s| s.reads.is_empty()));
        put(inner);
        assert_eq!(outer[0].reads, [(31, 7, 9, 1)]);
        put(outer);
        let fresh = take(3);
        assert_eq!(ptr, fresh[0].reads.as_ptr());
        assert!(fresh.iter().all(|s| !s.run
            && s.weight == 0
            && s.reads.is_empty()
            && s.writes.is_empty()
            && s.title_writes.is_empty()));
    }

    #[test]
    fn c33_summary_bounded_pool_keeps_no_overflow_capacity() {
        let mut rows = take(MAX_LISTS);
        rows[0]
            .reads
            .reserve_exact(MAX_BYTES / size_of::<(usize, usize, usize, u8)>() + 1);
        for s in &mut rows[1..] {
            s.writes.reserve_exact(64);
        }
        put(rows);
        let rows = take(MAX_LISTS);
        assert_eq!(rows[0].reads.capacity(), 0);
        let total = bytes(&rows) + rows.iter().map(|s| bytes(&s.writes)).sum::<usize>();
        assert!(total <= MAX_BYTES);
        put(take(MAX_LISTS + 1));
        assert!(CACHE.take().is_empty());
    }
}
