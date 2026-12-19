// SPDX-License-Identifier: GPL-3.0-or-later
//! C32 diagnostic. A veto only. After successful dependency planning choose
//! the original boundaries unchanged or the existing whole submission path.
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};

pub(super) fn select(
    request: Option<&str>,
    sched: bool,
    cpu: bool,
    diagnostics: bool,
    trace: bool,
) -> u64 {
    match (request, sched, cpu, diagnostics, trace) {
        (Some("2"), true, true, false, false) => 2,
        (Some("3"), true, true, false, false) => 3,
        _ => 0,
    }
}

pub(super) struct Cap {
    // The title's current origin token, then two low bits of charged work.
    token_and_extra: AtomicU64,
    whole: AtomicU64,
    omitted_splits: AtomicU64,
}

impl Cap {
    pub(super) const fn new() -> Self {
        Self {
            token_and_extra: AtomicU64::new(0),
            whole: AtomicU64::new(0),
            omitted_splits: AtomicU64::new(0),
        }
    }

    pub(super) fn counters(&self) -> [u64; 2] {
        [self.whole.load(Relaxed), self.omitted_splits.load(Relaxed)]
    }

    /// The caller still owns the original detached work, in original order,
    /// and holds the submission lock. Never move a boundary or reorder work.
    /// The budget refers to the current token on the submission thread,
    /// not a reconstruction of which title frame generated each recording.
    pub(super) fn keep_whole(&self, cap: u64, token: u64, bounds: &[usize]) -> bool {
        if !(2..=3).contains(&cap)
            || token == 0
            || token > u64::MAX >> 2
            || !(3..=4).contains(&bounds.len())
            || bounds[0] != 0
            || bounds.windows(2).any(|p| p[0] >= p[1])
        {
            return false;
        }
        let cost = bounds.len() as u64 - 2;
        let mut old = self.token_and_extra.load(Relaxed);
        loop {
            let previous = old >> 2;
            if token < previous {
                // In doubt, keep the validated path unchanged.
                return false;
            }
            let charged = if token == previous { old & 3 } else { 0 };
            if charged + cost > cap {
                self.whole.fetch_add(1, Relaxed);
                self.omitted_splits.fetch_add(cost, Relaxed);
                return true;
            }
            let new = (token << 2) | (charged + cost);
            match self
                .token_and_extra
                .compare_exchange_weak(old, new, Relaxed, Relaxed)
            {
                Ok(_) => return false,
                Err(observed) => old = observed,
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn early_cap_is_opt_in_cpu_only() {
        for value in [
            None,
            Some(""),
            Some("1"),
            Some("2"),
            Some("3"),
            Some("4"),
            Some("02"),
        ] {
            for mask in 0..16 {
                let cap = select(
                    value,
                    mask & 1 != 0,
                    mask & 2 != 0,
                    mask & 4 != 0,
                    mask & 8 != 0,
                );
                assert_eq!(
                    cap,
                    match (mask, value) {
                        (3, Some("2")) => 2,
                        (3, Some("3")) => 3,
                        _ => 0,
                    }
                );
            }
        }
    }
    #[test]
    fn early_cap_charges_boundaries_keeps_the_first_split_and_resets() {
        let c = Cap::new();
        let two = [0, 5, 8];
        let three = [0, 2, 5, 8];
        assert!(!c.keep_whole(2, 1, &three));
        assert!(c.keep_whole(2, 1, &two));
        assert!(!c.keep_whole(2, 2, &two));
        assert!(c.keep_whole(2, 2, &three));
        assert!(!c.keep_whole(2, 2, &two));
        assert!(c.keep_whole(2, 2, &two));
        assert_eq!(c.counters(), [3, 4]);
        for token in [0, 1, u64::MAX] {
            assert!(!c.keep_whole(2, token, &three));
        }
        for b in [
            &[][..],
            &[0],
            &[0, 8],
            &[0, 0, 8],
            &[0, 2, 1],
            &[1, 2, 3],
            &[0, 2, 3, 4, 8],
        ] {
            assert!(!c.keep_whole(2, 2, b));
        }
        assert!(!c.keep_whole(2, 3, &three));
        assert!(!c.keep_whole(0, 3, &three));
        assert_eq!(c.counters(), [3, 4]);
    }
    #[test]
    fn early_cap_simultaneous_proposals_share_one_token() {
        let c = Cap::new();
        std::thread::scope(|s| {
            for _ in 0..4 {
                s.spawn(|| {
                    for _ in 0..32 {
                        c.keep_whole(3, 8, &[0, 2, 3]);
                    }
                });
            }
        });
        assert_eq!(c.counters(), [125, 125]);
    }
}
