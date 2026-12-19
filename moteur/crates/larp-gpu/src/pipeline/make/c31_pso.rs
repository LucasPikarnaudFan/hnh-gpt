//! Admission policy only. The existing queue remains the sole owner of work.
use std::time::{Duration, Instant};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Target {
    NoColor,
    Mesh,
}

pub(super) fn target(colors: u32, async_geometry: bool, mesh: bool) -> Option<Target> {
    if colors == 0 {
        Some(Target::NoColor)
    } else if async_geometry && mesh {
        Some(Target::Mesh)
    } else {
        None
    }
}

/// Keep explicitly requested legacy behavior. C29 only considers warmed PSOs.
pub(super) fn supplement(legacy: bool, c29: bool, warmed: bool) -> bool {
    !legacy || (c29 && !warmed)
}

/// WAITING includes work in progress. Never borrow the final worker. A mesh
/// preload must leave room for the first synchronous no-color request.
pub(super) fn room(target: Target, workers: u64, pending: u64, unused: u64) -> bool {
    let (parallel, limit) = match target {
        Target::NoColor => (2, 24),
        Target::Mesh => (1, 12),
    };
    pending < workers.saturating_sub(1).min(parallel) && unused < limit
}

/// Free commit AND physical RAM. Cache only a denial. No sleeps, no reuse of
/// a positive sample, no memory query while holding the pipeline queue.
pub(super) fn enough(
    denied: &mut Option<Instant>,
    now: Instant,
    sample: impl FnOnce() -> Option<(u64, u64)>,
) -> bool {
    if denied.is_some_and(|t| now.saturating_duration_since(t) < Duration::from_millis(50)) {
        return false;
    }
    let ok = sample().is_some_and(|(commit, physical)| commit.min(physical) >= 4 << 30);
    *denied = (!ok).then_some(now);
    ok
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn no_color_and_depth_tested_mesh_only() {
        assert_eq!(target(0, false, false), Some(Target::NoColor));
        assert_eq!(target(0, false, true), Some(Target::NoColor));
        assert_eq!(target(1, true, true), Some(Target::Mesh));
        assert_eq!(target(1, true, false), None);
        assert_eq!(target(1, false, true), None);
        assert_eq!(target(3, false, false), None);
    }

    #[test]
    fn no_competition_with_an_explicit_hint_policy() {
        for warmed in [false, true] {
            assert!(supplement(false, false, warmed));
            assert!(!supplement(true, false, warmed));
            assert_eq!(supplement(true, true, warmed), !warmed);
        }
    }

    #[test]
    fn retain_spare_worker_and_headroom_for_synchronous_passes() {
        for workers in 0u64..=32 {
            for pending in 0..=32 {
                for target in [Target::NoColor, Target::Mesh] {
                    if room(target, workers, pending, 0) {
                        assert!(pending + 1 < workers);
                        assert!(pending < 2);
                        if target == Target::Mesh {
                            assert_eq!(pending, 0);
                        }
                    }
                }
            }
        }
        assert!(room(Target::NoColor, 4, 1, 23));
        assert!(!room(Target::NoColor, 4, 1, 24));
        assert!(room(Target::Mesh, 2, 0, 11));
        assert!(!room(Target::Mesh, 4, 0, 12));
        assert!(!room(Target::NoColor, 2, 1, 0));
    }

    #[test]
    fn low_or_unknown_memory_blocks_and_does_not_poll_per_bind() {
        let now = Instant::now();
        let min = 4 << 30;
        for free in [None, Some((min - 1, min)), Some((min, min - 1))] {
            let mut denied = None;
            assert!(!enough(&mut denied, now, || free));
            assert!(!enough(&mut denied, now + Duration::from_millis(49), || panic!()));
            let retry = now + Duration::from_millis(50);
            assert!(enough(&mut denied, retry, || Some((min, min))));
            assert!(!enough(&mut denied, retry, || None));
        }
    }
}
