//! C29 RC2. The vector owns the complete collection, in submission order.
//! For at most eight live copies we can use it directly instead of dirtying
//! and clearing an index that used to describe thousands of buffers.
use super::{FastMap, KEEP_BYTES};
use std::sync::OnceLock;
const LINEAR: usize = 8;
pub(super) fn enabled() -> bool {
    static ACTIVE: OnceLock<bool> = OnceLock::new();
    *ACTIVE.get_or_init(|| {
        let yes = crate::c29_profile::selected("INDEX");
        if yes {
            tracing::info!("hnh c29 index enabled=true");
        }
        yes
    })
}

// A normal doubling from 4096 to 8192 Gathered entries would discard the
// scratch buffer after a 4100-entry batch. Grow to the existing cap once.
// Above the cap, fall back to Vec growth and the normal release on recycle.
#[inline]
fn next_capacity<T>(rows: &mut Vec<T>) {
    let n = rows.len();
    let limit = KEEP_BYTES / std::mem::size_of::<T>().max(1);
    if n == rows.capacity() && n > limit / 2 {
        if n < limit {
            rows.reserve_exact(limit - n);
        } else if n == limit && !limit.is_power_of_two() {
            // Return to the size Vec would have used without the cap.
            // Avoid a jump from 5461 to 10922 instead of 8192.
            rows.reserve_exact(limit.next_power_of_two() - n);
        }
    }
}

#[inline]
pub(super) fn slot<T>(
    rows: &mut Vec<T>,
    map: &mut FastMap<usize, usize>,
    k: usize,
    key: impl Fn(&T) -> usize,
    make: impl FnOnce() -> T,
) -> usize {
    let n = rows.len();
    if map.is_empty() {
        debug_assert!(n <= LINEAR);
        if let Some(i) = rows.iter().position(|v| key(v) == k) {
            return i;
        }
        if n < LINEAR {
            rows.push(make());
            return n;
        }
        // Promote only on the ninth distinct copy. Keep the table until
        // it is fully emptied, even if a partial flush leaves one row.
        map.reserve(n + 1);
        for (i, v) in rows.iter().enumerate() {
            map.insert(key(v), i);
        }
    }
    *map.entry(k).or_insert_with(|| {
        next_capacity(rows);
        rows.push(make());
        n
    })
}

#[inline]
pub(super) fn locate<T>(
    rows: &[T],
    map: &FastMap<usize, usize>,
    k: usize,
    key: impl Fn(&T) -> usize,
) -> Option<usize> {
    if map.is_empty() {
        debug_assert!(rows.len() <= LINEAR);
        rows.iter().position(|v| key(v) == k)
    } else {
        map.get(&k).copied()
    }
}

#[inline]
pub(super) fn remove<T>(
    rows: &mut Vec<T>,
    map: &mut FastMap<usize, usize>,
    k: usize,
    key: impl Fn(&T) -> usize,
) -> Option<T> {
    let indexed = !map.is_empty();
    let at = if indexed {
        map.remove(&k)
    } else {
        rows.iter().position(|v| key(v) == k)
    }?;
    let result = rows.swap_remove(at);
    if indexed && let Some(other) = rows.get(at) {
        *map.get_mut(&key(other))
            .expect("moved refresh missing from index") = at;
    }
    Some(result)
}

// Count at flush only, never per lookup. A partial flush can lower the
// observed size, so this is not a count of capacity changes.
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
static SIZES: [AtomicU64; 5] = [const { AtomicU64::new(0) }; 5];
#[inline]
pub(super) fn record(n: usize) {
    let bucket = match n {
        0 => return,
        1..=LINEAR => 0,
        9..=64 => 1,
        65..=4096 => 2,
        _ if n <= KEEP_BYTES / std::mem::size_of::<super::Gathered>() => 3,
        _ => 4,
    };
    SIZES[bucket].fetch_add(1, Relaxed);
}
pub(super) fn line() {
    let sizes = SIZES.each_ref().map(|x| x.load(Relaxed));
    if sizes.iter().any(|&v| v > 0) {
        tracing::info!(
            small = sizes[0],
            medium = sizes[1],
            normal = sizes[2],
            edge = sizes[3],
            oversize = sizes[4],
            "hnh c29 index cumulative"
        );
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    fn push(v: &mut Vec<usize>, m: &mut FastMap<usize, usize>, k: usize) -> usize {
        slot(v, m, k, |x| *x, || k)
    }
    #[test]
    fn c29_index_duplicates_promotion_and_swap() {
        let mut v = vec![];
        let mut m = FastMap::default();
        for i in 0..4 {
            assert_eq!(push(&mut v, &mut m, i), i);
        }
        for i in 0..4 {
            assert_eq!(push(&mut v, &mut m, i), i);
        }
        assert!(m.is_empty());
        assert_eq!(remove(&mut v, &mut m, 1, |x| *x), Some(1));
        assert_eq!(locate(&v, &m, 3, |x| *x), Some(1));
        push(&mut v, &mut m, 1);
        for i in 4..LINEAR {
            push(&mut v, &mut m, i);
        }
        assert!(m.is_empty());
        push(&mut v, &mut m, LINEAR);
        assert_eq!(m.len(), LINEAR + 1);
        for k in [3, 0, 2, 1, 4].into_iter().chain(5..=LINEAR) {
            assert_eq!(remove(&mut v, &mut m, k, |x| *x), Some(k));
            for (i, x) in v.iter().enumerate() {
                assert_eq!(m[x], i);
            }
        }
        assert!(v.is_empty() && m.is_empty());
        assert_eq!(push(&mut v, &mut m, 4), 0);
        assert!(m.is_empty());
    }
    #[test]
    fn c29_index_partial_flush_equivalence() {
        let mut seed = 0x9d37u64;
        let mut rows = Vec::new();
        let mut map = FastMap::default();
        let mut prior = Vec::new();
        for i in 0..65_536 {
            seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1);
            let k = (seed >> 32) as usize % [2, 4, 5, 8, 64, 1024][(i / 512) % 6];
            let old = prior.iter().position(|x| *x == k);
            assert_eq!(old, locate(&rows, &map, k, |v| *v));
            match seed >> 60 {
                0..=4 => assert_eq!(
                    remove(&mut rows, &mut map, k, |x| *x),
                    old.map(|j| prior.swap_remove(j))
                ),
                5 if i % 7 == 0 => {
                    map.clear();
                    rows.clear();
                    prior.clear();
                }
                _ => {
                    let at = old.unwrap_or_else(|| {
                        prior.push(k);
                        prior.len() - 1
                    });
                    assert_eq!(push(&mut rows, &mut map, k), at);
                }
            }
            assert_eq!(rows, prior);
            assert!(map.len() == rows.len() || (map.is_empty() && rows.len() <= LINEAR));
        }
    }
    #[test]
    fn c29_index_grows_to_cap_then_releases() {
        use super::super::{Gathered, Reuse};
        let sz = std::mem::size_of::<Gathered>();
        let mut rows: Vec<[usize; 6]> = vec![];
        if !cfg!(feature = "diagnostics") {
            assert_eq!(sz, std::mem::size_of::<[usize; 6]>());
        }
        let cap = KEEP_BYTES / std::mem::size_of::<[usize; 6]>();
        for i in 0..cap {
            next_capacity(&mut rows);
            rows.push([i; 6]);
        }
        assert!(rows.capacity() <= cap);
        let had = rows.capacity();
        rows.reuse();
        assert_eq!(rows.capacity(), had);
        rows.resize(cap, [0; 6]);
        next_capacity(&mut rows);
        rows.push([1; 6]);
        assert_eq!(rows.capacity(), cap.next_power_of_two());
        rows.reuse();
        assert_eq!(rows.capacity(), 0);
    }
}
