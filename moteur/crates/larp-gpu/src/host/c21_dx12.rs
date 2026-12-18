//! C21 A1, D3D12 batch adapter v1. All lists remain owned by the two
//! vectors on the submitting thread. No raw handles and no fence changes.
use std::sync::OnceLock;
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};

fn enabled() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| std::env::var("LARP_HNH_C21_GPU_PREFIX").as_deref() == Ok("1"))
}

static TRIED: AtomicU64 = AtomicU64::new(0);
static REUSED: AtomicU64 = AtomicU64::new(0);
static KEPT: AtomicU64 = AtomicU64::new(0);

/// Calls to the baseline are left intact when the prefix already has
/// room or when the submit-thread scratch vector would have to grow.
/// Only handles the case in which prefix.append(target) would grow prefix.
pub(super) fn prepend_v1<T>(prefix: &mut Vec<T>, target: &mut Vec<T>, ends: &mut [usize]) -> bool {
    if prefix.is_empty() || !enabled() {
        return false;
    }
    TRIED.fetch_add(1, Relaxed);
    let bytes = target.capacity().saturating_mul(std::mem::size_of::<T>());
    if !reuse(prefix, target, ends) {
        return false;
    }
    REUSED.fetch_add(1, Relaxed);
    KEPT.fetch_add(bytes as u64, Relaxed);
    true
}

fn reuse<T>(prefix: &mut Vec<T>, target: &mut Vec<T>, ends: &mut [usize]) -> bool {
    let n = prefix.len();
    let Some(total) = target.len().checked_add(n) else {
        return false;
    };
    if n == 0
        || total > target.capacity()
        || total <= prefix.capacity()
        || ends.iter().any(|&index| index > target.len())
    {
        return false;
    }
    // Append drains only the helper vector. rotate_right preserves the
    // order of both subsequences, including leading and repeated fences.
    target.append(prefix);
    target.rotate_right(n);
    for end in ends {
        *end += n;
    }
    true
}

pub(super) fn line() {
    if enabled() {
        let eligible_calls = TRIED.swap(0, Relaxed);
        let grow_calls_avoided = REUSED.swap(0, Relaxed);
        let retained_capacity_sum_bytes = KEPT.swap(0, Relaxed);
        tracing::info!(
            eligible_calls,
            grow_calls_avoided,
            retained_capacity_sum_bytes,
            "hnh c21 D3D12 prefix v1"
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn c21_prefix_preserves_order_boundaries_and_storage() {
        let mut used = 0;
        for prefix_count in 0..=17 {
            for main_count in 0..=64 {
                for spare in [0, 4, 64] {
                    let mut prefix = Vec::with_capacity(prefix_count);
                    prefix.extend(0..prefix_count);
                    let mut target = Vec::with_capacity(main_count + spare);
                    target.extend(prefix_count..prefix_count + main_count);
                    let mut ends = [0, 0, main_count / 2, main_count / 2, main_count];
                    let ptr = target.as_ptr();
                    let capacity = target.capacity();
                    let original = ends;
                    if reuse(&mut prefix, &mut target, &mut ends) {
                        used += 1;
                        assert_eq!(capacity, target.capacity());
                        assert_eq!(ptr, target.as_ptr());
                    } else {
                        assert_eq!(original, ends);
                        assert_eq!(prefix.len(), prefix_count);
                        // Baseline helper.
                        prefix.append(&mut target);
                        std::mem::swap(&mut target, &mut prefix);
                        for end in &mut ends {
                            *end += prefix_count;
                        }
                    }
                    assert!(prefix.is_empty());
                    assert!(target.into_iter().eq(0..prefix_count + main_count));
                    assert_eq!(ends, original.map(|i| i + prefix_count));
                }
            }
        }
        assert!(used > 1000);
    }
    #[test]
    fn c21_noclone_releases_exactly_once_and_invalid_index_does_not_mutate() {
        use std::rc::Rc;
        let owner = Rc::new(1);
        let mut target = Vec::with_capacity(32);
        target.extend((0..10).map(|_| Rc::clone(&owner)));
        let mut prefix = vec![Rc::clone(&owner)];
        assert!(!reuse(&mut prefix, &mut target, &mut [usize::MAX]));
        assert_eq!((prefix.len(), target.len()), (1, 10));
        assert!(reuse(&mut prefix, &mut target, &mut [0, 1]));
        assert_eq!(Rc::strong_count(&owner), 12);
        drop(target);
        drop(prefix);
        assert_eq!(Rc::strong_count(&owner), 1);
    }
}
