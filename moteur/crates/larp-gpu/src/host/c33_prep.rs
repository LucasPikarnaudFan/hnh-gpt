// SPDX-License-Identifier: GPL-3.0-or-later
//! Synchronous borrowed runs and bounded numeric order reuse.
//! No ownership changes. The submit callback is entered exactly once.
const INLINE: usize = 32;

#[inline]
pub(super) fn select(
    request: Option<&str>,
    sched: bool,
    cpu: bool,
    diagnostics: bool,
    trace: bool,
) -> bool {
    request == Some("1") && sched && cpu && !diagnostics && !trace
}

/// Preserve order and repetitions. The slice of references is local to this
/// call. Host resources and detached recordings still outlive the flight.
#[inline]
pub(super) fn with_runs<'a, T, U: 'a, R>(
    lists: &'a [T],
    order: &[usize],
    active: bool,
    host: impl Fn(&'a T) -> &'a U,
    submit: impl FnOnce(&[&'a U]) -> R,
) -> R {
    if active && !order.is_empty() && order.len() <= INLINE {
        let first = host(&lists[order[0]]);
        let mut stack = [first; INLINE];
        for (dst, &src) in stack[1..].iter_mut().zip(&order[1..]) {
            *dst = host(&lists[src]);
        }
        submit(&stack[..order.len()])
    } else {
        let runs: Vec<_> = order.iter().map(|&i| host(&lists[i])).collect();
        submit(&runs)
    }
}

/// Called exclusively after sendprep::fits checked identity order. The
/// records are indexed locally from zero again in each resulting group.
/// Don't keep a large original allocation for a tiny final flight.
#[inline]
pub(super) fn order(spare: &mut Option<Vec<usize>>, len: usize, last: bool) -> Vec<usize> {
    if last
        && let Some(mut map) = spare.take()
        && map.len() >= len
        && map.capacity() <= len.saturating_mul(2)
    {
        map.truncate(len);
        return map;
    }
    (0..len).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn c33_inline_keeps_repeated_and_permuted_runs() {
        let source: Vec<_> = (0..100).map(|k| (k, k + 100)).collect();
        for n in 0..=96 {
            let order: Vec<_> = (0..n).map(|k| (35 * k + 11) % 100).collect();
            for active in [true, false] {
                let mut count = 0;
                let out = with_runs(
                    &source,
                    &order,
                    active,
                    |t| &t.1,
                    |r| {
                        count += 1;
                        r.iter().map(|&&v| v).collect::<Vec<_>>()
                    },
                );
                assert_eq!(count, 1);
                assert_eq!(out, order.iter().map(|i| i + 100).collect::<Vec<_>>());
            }
        }
    }
    #[test]
    fn c33_use_identity_order_once_only_for_a_bounded_final_group() {
        for len in 0..=64usize {
            let initial: Vec<usize> = (0..64).collect();
            let ptr = initial.as_ptr();
            let mut slot = Some(initial);
            for last in [false, true] {
                let got = order(&mut slot, len, last);
                assert_eq!(got, (0..len).collect::<Vec<_>>());
                if last && len >= 32 {
                    assert_eq!(got.as_ptr(), ptr);
                }
                assert_eq!(slot.is_none(), last);
            }
        }
    }
    #[test]
    fn c33_requires_explicit_cpu_route() {
        for mask in 0..16 {
            for arg in [None, Some("1"), Some("2"), Some("0"), Some("")] {
                assert_eq!(
                    select(
                        arg,
                        mask & 1 != 0,
                        mask & 2 != 0,
                        mask & 4 != 0,
                        mask & 8 != 0
                    ),
                    mask == 3 && arg == Some("1")
                );
            }
        }
    }
}
