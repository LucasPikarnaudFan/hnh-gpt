//! C31. Preserve a larger free interval by consuming a smaller hole in the
//! same heap. No movement, no heap growth decisions, no search on release.
use std::collections::BTreeMap;
use std::ops::Bound::{Excluded, Unbounded};

const LOOKAHEAD: usize = 4;

pub(super) fn requested(choice: Option<&str>) -> bool {
    match choice {
        None => true,
        Some(v) => v.trim() == "1",
    }
}

pub(super) fn scan_enabled(vram: bool, old_memory: bool, choice: Option<&str>, profile: bool) -> bool {
    vram && !old_memory && choice.map_or(profile, |v| v.trim() == "1")
}

/// RC2. Same winning heap and first fit as the two RC1 pool searches. Hand
/// the winning cursor directly to the four-neighbour scan. The result names
/// the free range, not a cursor: it never outlives the read of the free map.
/// The final bit preserves the original exact/smaller counter semantics.
#[inline]
pub(super) fn scan<'a>(
    heaps: impl Iterator<Item = (usize, u64, &'a BTreeMap<u64, u64>)>,
    len: u64,
) -> Option<(u64, usize, u64, u64, bool)> {
    let mut limit = None;
    let mut winner = None;
    for (i, free, ranges) in heaps {
        // A tie keeps the earlier slot. No valid hole can exceed all free
        // space on its own heap. Both invariants are shared with C29.
        if free < len || limit.is_some_and(|min| free >= min) {
            continue;
        }
        let mut cursor = ranges.iter();
        let Some((&at, &n)) = cursor.find(|&(_, &size)| size >= len) else {
            continue;
        };
        if free == len {
            return Some((free, i, at, n, false));
        }
        limit = Some(free);
        winner = Some((free, i, at, n, cursor));
    }
    let (free, i, at, n, rest) = winner?;
    let mut best = (at, n);
    if n > len && free.saturating_sub(n) >= len {
        for (&offset, &size) in rest.take(LOOKAHEAD) {
            if size >= len && size < best.1 {
                best = (offset, size);
                if size == len {
                    break;
                }
            }
        }
    }
    Some((free, i, best.0, best.1, best.0 != at))
}

/// Caller holds the pool lock. The initial interval is first fit on the
/// fullest suitable heap, so every interval before it is too small.
#[inline]
pub(super) fn reuse(
    ranges: &BTreeMap<u64, u64>,
    free: u64,
    first: (u64, u64),
    len: u64,
) -> (u64, u64) {
    let (at, n) = first;
    if n <= len || free.saturating_sub(n) < len || ranges.len() < 2 {
        return first;
    }
    // At most four neighbors, never all holes on all candidate heaps.
    // An exact hit removes one range and avoids inserting a split tail.
    let mut best = first;
    for (&offset, &size) in ranges.range((Excluded(at), Unbounded)).take(LOOKAHEAD) {
        if size == len {
            return (offset, size);
        }
        if size > len && size < best.1 {
            best = (offset, size);
        }
    }
    best
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn c31_vram_scan_independent_control_respects_legacy_modes() {
        assert!(!scan_enabled(true, false, None, false));
        assert!(scan_enabled(true, false, None, true));
        assert!(scan_enabled(true, false, Some("1"), false));
        assert!(!scan_enabled(true, false, Some("0"), true));
        assert!(!scan_enabled(false, false, Some("1"), true));
        assert!(!scan_enabled(true, true, Some("1"), true));
        assert!(!scan_enabled(true, false, Some("unknown"), true));
    }

    #[test]
    fn c31_vram_scan_skips_impossible_heaps_and_preserves_ties() {
        let a = BTreeMap::from([(0, 5), (10, 4), (20, 1), (30, 4), (40, 1), (50, 2)]);
        let smaller = BTreeMap::from([(0, 1), (2, 1), (4, 1)]);
        let tie = BTreeMap::from([(0, 2), (10, 15)]);
        assert_eq!(
            scan(
                [(1, 17, &a), (3, 3, &smaller), (4, 17, &tie)].into_iter(),
                2
            ),
            Some((17, 1, 10, 4, true))
        );
        let exact = BTreeMap::from([(5, 2)]);
        let never = std::iter::once_with(|| panic!("read past a full match"));
        assert_eq!(
            scan([(0, 17, &a), (9, 2, &exact)].into_iter().chain(never), 2),
            Some((2, 9, 5, 2, false))
        );
    }

    #[test]
    fn c31_vram_scan_matches_rc1_choices_and_accounting() {
        let mut state = 0x7e35_4ff8_61u64;
        let mut next = || {
            state = state.wrapping_mul(6364136223846793005).wrapping_add(1);
            state >> 32
        };
        for _ in 0..768 {
            let heaps: Vec<_> = (0..next() % 15)
                .map(|_| {
                    let map: BTreeMap<_, _> = (0..next() % 24)
                        .map(|j| (j * 64, 1 + next() % 32))
                        .collect();
                    (map.values().sum::<u64>(), map)
                })
                .collect();
            for len in 1..=34 {
                let slots = || heaps.iter().enumerate().map(|(i, (free, m))| (i, *free, m));
                let first = slots()
                    .filter_map(|(i, free, m)| {
                        let (&a, &n) = m.iter().find(|&(_, &n)| n >= len)?;
                        Some((free, i, a, n))
                    })
                    .min_by_key(|r| r.0);
                let reference = first.map(|(free, i, a, n)| {
                    let (at, size) = reuse(&heaps[i].1, free, (a, n), len);
                    (free, i, at, size, at != a)
                });
                assert_eq!(scan(slots(), len), reference);
            }
        }
    }

    #[test]
    fn c31_vram_switch_and_search_bound() {
        assert!(requested(None) && requested(Some("1")));
        assert!(!requested(Some("0")) && !requested(Some("unknown")));
        let mut r = BTreeMap::from([(0, 5), (8, 3), (12, 1), (14, 4), (20, 1), (22, 2)]);
        assert_eq!(reuse(&r, 16, (0, 5), 2), (8, 3));
        r.insert(20, 2);
        assert_eq!(reuse(&r, 17, (0, 5), 2), (20, 2));
        assert_eq!(reuse(&r, 17, (0, 5), 5), (0, 5));
    }

    #[test]
    fn c31_vram_preserves_contiguous_room_and_existing_first_fit() {
        let mib = 1 << 20;
        let mut r = BTreeMap::from([(0, 32 * mib), (40 * mib, 4 * mib)]);
        let take = reuse(&r, 36 * mib, (0, 32 * mib), 4 * mib);
        assert_eq!(take, (40 * mib, 4 * mib));
        r.remove(&take.0);
        assert_eq!(r, BTreeMap::from([(0, 32 * mib)]));
        assert_eq!(reuse(&r, 32 * mib, (0, 32 * mib), mib), (0, 32 * mib));
    }

    #[test]
    fn c31_vram_choices_are_free_and_never_cut_another_interval() {
        for mask in 1..=0xfffu32 {
            let mut r = BTreeMap::new();
            for i in 0..12 {
                if mask & (1 << i) != 0 {
                    r.insert(i * 16, 1 + (7 * i + u64::from(mask)) % 9);
                }
            }
            let free = r.values().sum::<u64>();
            for len in 1..=9 {
                let Some((&at, &n)) = r.iter().find(|&(_, &n)| n >= len) else {
                    continue;
                };
                let choice = reuse(&r, free, (at, n), len);
                assert_eq!(r.get(&choice.0), Some(&choice.1));
                assert!(choice.1 >= len);
                assert!(choice == (at, n) || (choice.0 > at && choice.1 < n));
            }
        }
    }
}
