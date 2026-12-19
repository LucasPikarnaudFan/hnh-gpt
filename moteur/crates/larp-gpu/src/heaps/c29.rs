//! C29. Skip impossible or already dominated free-range lookups. The heap lock,
//! allocation order, fragmentation policy and resource lifetime stay with the caller.
use std::collections::BTreeMap;

const MIB: u64 = 1 << 20;
const LOW: u64 = 2560 * MIB;
const HEALTHY: u64 = 3072 * MIB;

#[inline]
pub(super) fn choose<'a>(
    pieces: impl Iterator<Item = (usize, u64, &'a BTreeMap<u64, u64>)>,
    len: u64,
) -> Option<(u64, usize, u64, u64)> {
    let mut best = None;
    for (i, free, ranges) in pieces {
        // Iteration is in heap slot order. Equal free sizes never beat the
        // earlier slot. Total space is an upper bound on the largest hole.
        if free < len || best.is_some_and(|(prior, ..): (u64, usize, u64, u64)| prior <= free) {
            continue;
        }
        let Some((&at, &n)) = ranges.iter().find(|&(_, &n)| n >= len) else { continue };
        best = Some((free, i, at, n));
        if free == len {
            break;
        }
    }
    best
}

#[inline]
pub(super) fn two_fit(holes: impl Iterator<Item = u64>, piece: u64) -> bool {
    let mut seen = false;
    for n in holes {
        if n >= piece {
            if seen || n - piece >= piece {
                return true;
            }
            seen = true;
        }
    }
    false
}

// This signal affects only speculative upload growth and idle, fully free
// upload heaps. No residency, texture cache, active allocation or DXGI change.
#[derive(Default)]
pub(super) struct Pressure {
    tight: bool,
    low: u8,
    healthy: u8,
    last: Option<u64>,
}

impl Pressure {
    pub(super) fn sample(&mut self, now: u64, available: Option<u64>) -> bool {
        if self.last.is_some_and(|prev| now < prev || now - prev > 4_000) {
            *self = Self::default();
        }
        let Some(bytes) = available else {
            *self = Self::default();
            return false;
        };
        if self.last.is_some_and(|prev| now - prev < 750) {
            return self.tight;
        }
        self.last = Some(now);
        self.low = if bytes < LOW { self.low.saturating_add(1) } else { 0 };
        self.healthy = if bytes >= HEALTHY { self.healthy.saturating_add(1) } else { 0 };
        if self.low >= 3 {
            self.tight = true;
        } else if self.healthy >= 5 {
            self.tight = false;
        }
        self.tight
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn c29_exact_fit_stops_and_ties_keep_first_slot() {
        let map = BTreeMap::from([(8, 2)]);
        let never = std::iter::once_with(|| panic!("looked beyond exact fit"));
        assert_eq!(choose([(5, 2, &map)].into_iter().chain(never), 2), Some((2, 5, 8, 2)));
        let a = BTreeMap::from([(4, 3), (9, 1)]);
        let b = BTreeMap::from([(0, 4)]);
        assert_eq!(choose([(2, 4, &a), (3, 4, &b)].into_iter(), 2), Some((4, 2, 4, 3)));
    }
    #[test]
    fn c29_fragmented_heaps_fail_and_first_fit_stays_stable() {
        let broken = BTreeMap::from([(0, 1), (2, 1), (4, 1)]);
        let viable = BTreeMap::from([(1, 1), (3, 3), (10, 2)]);
        assert_eq!(choose([(0, 3, &broken)].into_iter(), 2), None);
        assert_eq!(choose([(0, 3, &broken), (3, 6, &viable)].into_iter(), 2), Some((6, 3, 3, 3)));
    }
    #[test]
    fn c29_randomized_order_matches_reference() {
        let mut s = 1_u64;
        let mut rand = || {
            s = s.wrapping_mul(6364136223846793005).wrapping_add(1);
            s >> 32
        };
        for _ in 0..512 {
            let group: Vec<_> = (0..rand() % 17)
                .map(|_| {
                    let free = (0..rand() % 11).map(|i| (i * 34, 1 + rand() % 32)).collect::<BTreeMap<_, _>>();
                    (free.values().sum::<u64>(), free)
                })
                .collect();
            for len in 1..=33 {
                let pieces = || group.iter().enumerate().map(|(i, (total, map))| (i, *total, map));
                let baseline = pieces()
                    .filter_map(|(i, free, map)| {
                        let (&at, &n) = map.iter().find(|&(_, &n)| n >= len)?;
                        Some((free, i, at, n))
                    })
                    .min_by_key(|v| v.0);
                assert_eq!(choose(pieces(), len), baseline);
                let holes = || group.iter().flat_map(|(_, m)| m.values().copied());
                assert_eq!(two_fit(holes(), len), holes().map(|n| n / len).sum::<u64>() >= 2);
            }
        }
    }
    #[test]
    fn c29_spare_capacity_counts_holes_not_aggregate_bytes() {
        assert!(!two_fit([31, 31, 31].into_iter(), 32));
        assert!(!two_fit([63, 1].into_iter(), 32));
        assert!(two_fit([32, 32].into_iter(), 32));
        assert!(two_fit([64].into_iter().chain(std::iter::once_with(|| panic!())), 32));
    }
    #[test]
    fn c29_pressure_requires_sustained_low_and_recovery() {
        let mut q = Pressure::default();
        for t in [0, 100, 300, 1000, 2000, 3000, 4000] {
            assert!(!q.sample(t, Some(if t == 2000 { LOW } else { LOW - 1 })));
        }
        assert!(q.sample(5000, Some(LOW - 1)));
        assert!(q.sample(6000, Some(HEALTHY - 1)));
        for i in 7..11 {
            assert!(q.sample(i * 1000, Some(HEALTHY)));
        }
        assert!(!q.sample(11000, Some(HEALTHY)));
    }
    #[test]
    fn c29_missing_stale_or_reversed_samples_clear_pressure() {
        for (now, val) in [(3000, None), (6200, Some(0)), (500, Some(0))] {
            let mut q = Pressure::default();
            for t in [0, 1000, 2000] {
                q.sample(t, Some(0));
            }
            assert!(q.tight);
            assert!(!q.sample(now, val));
        }
    }
}
