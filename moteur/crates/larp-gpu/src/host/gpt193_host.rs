//! CPU-only shortcuts in the submission planner. No cross-submission state.
use super::{FastMap, Step, WHY_RUN, blocked_by_steps};
use std::{cell::LazyCell, sync::OnceLock};

pub(super) fn enabled() -> bool {
    static ENABLED: OnceLock<bool> = OnceLock::new();
    *ENABLED.get_or_init(|| std::env::var("HNH_GPT_193_HOST").as_deref() == Ok("1"))
}

/// Input tuples are (copy, list, start, end), in the original step order.
/// The immutable input is local to this submission. Nothing on the device
/// can change it between planning and the first actual hazard query.
pub(super) fn shader_writes<'a>(
    defer: bool,
    writes: impl Iterator<Item = (usize, usize, usize, usize)> + 'a,
) -> impl Fn(usize, usize, usize, usize) -> bool + 'a {
    let index = LazyCell::new(move || {
        let mut map: FastMap<usize, Vec<(usize, usize, usize)>> = FastMap::default();
        for (copy, list, from, to) in writes {
            map.entry(copy).or_default().push((list, from, to));
        }
        map
    });
    if !defer {
        let _ = LazyCell::force(&index);
    }
    move |copy, before_list, from, to| {
        LazyCell::force(&index).get(&copy).is_some_and(|w| {
            w.iter().any(|&(l, a, b)| l < before_list && a < to && from < b)
        })
    }
}

/// Once a prior list established WHY_READ the first stat has already won.
/// Only a wildcard can change the outcome. Never skip acquisition of the
/// list's deferred lock or the search for that higher priority reason.
pub(super) fn scan_list(
    prior_read: bool,
    written: &[(usize, usize)],
    by_copy: &[(usize, usize, usize)],
    steps: &[Step],
) -> Option<(usize, Option<usize>)> {
    if prior_read {
        return steps.iter().any(|s| matches!(s, Step::Run(_))).then_some((WHY_RUN, None));
    }
    blocked_by_steps(written, by_copy, steps)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::host::{StepFrom, WHY_READ};
    use std::cell::Cell;

    #[test]
    fn builds_once_on_demand_and_preserves_strict_limits() {
        let visits = Cell::new(0);
        let data = [(7, 0, 3, 5), (9, 1, 2, 4), (7, 3, 2, 11), (7, 3, 3, 5)];
        let delayed = shader_writes(true, data.into_iter().inspect(|_| visits.set(visits.get() + 1)));
        assert_eq!(visits.get(), 0);
        let eager = shader_writes(false, data.into_iter());
        for copy in [7, 9, 42] {
            for before in [0, 1, 2, 3, 4, usize::MAX] {
                for from in 0..12 {
                    for to in from..=12 {
                        let expected = data.iter().any(|&(c, l, a, b)| {
                            c == copy && l < before && a < to && from < b
                        });
                        assert_eq!(delayed(copy, before, from, to), expected);
                        assert_eq!(eager(copy, before, from, to), expected);
                    }
                }
            }
        }
        assert_eq!(visits.get(), data.len());
        assert!(!shader_writes(true, std::iter::empty())(7, usize::MAX, 1, 10));
    }

    #[test]
    fn no_query_skips_entire_input_only_when_enabled() {
        for defer in [true, false] {
            let visits = Cell::new(0);
            let writes = [(1, 0, 1, 2)].into_iter().inspect(|_| visits.set(visits.get() + 1));
            drop(shader_writes(defer, writes));
            assert_eq!(visits.get(), if defer { 0 } else { 1 });
        }
    }

    #[test]
    fn every_three_list_combination_preserves_first_stat_and_wildcard_priority() {
        let lists = [
            vec![],
            vec![Step::HostRead(30, 2, Box::new(|| {}))],
            vec![Step::HostRead(11, 1, Box::new(|| {}))],
            vec![Step::Copy(15, 70, 2, StepFrom::CopyResource)],
            vec![Step::Fill(90, 12, 3, StepFrom::FillTable), Step::Run(Box::new(|| {}))],
            vec![Step::Run(Box::new(|| {})), Step::HostRead(11, 1, Box::new(|| {}))],
        ];
        let written = [(10, 20)];
        for a in &lists {
            for b in &lists {
                for c in &lists {
                    let expected = blocked_by_steps(&written, &[], a.iter().chain(b).chain(c));
                    for enabled in [false, true] {
                        let mut result = None;
                        for steps in [a, b, c] {
                            if let Some((why, stat)) = scan_list(enabled && result.is_some(), &written, &[], steps) {
                                if why == WHY_RUN {
                                    result = Some((WHY_RUN, None));
                                    break;
                                }
                                if result.is_none() {
                                    result = Some((WHY_READ, stat));
                                }
                            }
                        }
                        assert_eq!(result, expected);
                    }
                }
            }
        }
    }
}
