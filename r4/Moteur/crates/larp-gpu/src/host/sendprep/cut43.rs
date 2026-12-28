// SPDX-License-Identifier: GPL-3.0-or-later
//! Planning only. A Run in the remaining suffix has unconditional priority.
//! Defer prefix materialisation to the first cut at which it can be used.
//! A failed cut must still advance the original attempt and veto counters.
#[derive(Default)]
pub(super) struct Cuts43 {
    // Unknown, exhausted, or the first veto still in the suffix.
    // Stop at the first blocker, even when MAX_TRIES is reached early.
    first: Option<usize>,
    exhausted: bool,
}
impl Cuts43 {
    #[inline]
    pub(super) fn veto<T>(&mut self, rest: &[T], at: usize, run: impl Fn(&T) -> bool) -> bool {
        if self.exhausted {
            return false;
        }
        if self.first.is_some_and(|i| at <= i) {
            return true;
        }
        self.first = rest.iter().position(run).map(|i| at + i);
        self.exhausted = self.first.is_none();
        !self.exhausted
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn every_cut_and_partial_prefix_agree() {
        for n in 1..=11 {
            for mask in 0..(1 << n) {
                let v: Vec<_> = (0..n).map(|i| (mask >> i) & 1 != 0).collect();
                for first in 0..n {
                    let mut fast = Cuts43::default();
                    let mut covered = 0;
                    let mut folded = Vec::new();
                    for at in first..=n {
                        let after = &v[at..];
                        let blocked = fast.veto(after, at, |&run| run);
                        assert_eq!(blocked, after.iter().any(|&run| run));
                        if !blocked {
                            folded.extend(covered..at);
                            covered = at;
                            assert!(folded.iter().copied().eq(0..at));
                        }
                    }
                }
            }
        }
    }
    #[test]
    fn repeated_veto_never_rescans_suffix() {
        let mut gate = Cuts43::default();
        let data = [false, false, true, false, false];
        assert!(gate.veto(&data, 0, |&v| v));
        assert!(gate.veto(&data[2..], 2, |_| panic!("second scan")));
        assert!(!gate.veto(&data[3..], 3, |&v| v));
        assert!(!gate.veto(&data[4..], 4, |_| panic!("already exhausted")));
    }
    #[test]
    fn no_lookahead_beyond_first_blocker() {
        let mut gate = Cuts43::default();
        let data = [1, 0, 0, 1, 1];
        assert!(gate.veto(&data, 0, |&b| {
            assert_eq!(b, 1);
            true
        }));
        assert!(gate.veto(&data[1..], 1, |&b| b == 1));
        assert!(gate.veto(&data[3..], 3, |_| panic!("revisited")));
        assert!(gate.veto(&data[4..], 4, |&b| b == 1));
    }
}
