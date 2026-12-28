//! C34: reuse exactly one already fitted worker, only for live draw/dispatch
//! requests. No new thread, driver queue or speculative pipeline is created.
const GIB: u64 = 1 << 30;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) struct Extra {
    pub(crate) index: usize,
    retained: bool,
}

impl Extra {
    /// Preserve all startup/bulk duties the worker already had. A previously
    /// retired worker must not expand the bulk pool at a later loading fence.
    pub(crate) fn isolated(self, bulk: bool, holding: bool) -> bool {
        !bulk || (self.retained && !holding)
    }
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct Policy {
    pub(crate) enabled: bool,
    pub(crate) manual: bool,
    pub(crate) logical: usize,
    pub(crate) ram_gib: Option<u64>,
    pub(crate) background: usize,
    pub(crate) requested: usize,
    pub(crate) steady: usize,
    pub(crate) initial: usize,
}

impl Policy {
    pub(crate) fn select(self) -> Option<Extra> {
        // Windows reports usable, rather than nominal, memory. Leave room
        // for hardware reservations on machines fitted with 32 GiB.
        if !self.enabled || self.manual || self.logical < 16 || self.ram_gib.unwrap_or(0) < 30
            || !(3..=6).contains(&self.background) || self.requested != self.background
            || self.steady < self.requested || self.initial <= self.requested
        {
            return None;
        }
        // No other requested-only waiter here. A denial cannot swallow
        // another worker's sole Requested notification.
        Some(Extra { index: self.requested, retained: self.steady == self.requested })
    }
}

/// A launcher-managed world limit is marked explicitly. Never infer that
/// a numerical override was automatic just because it matches the default.
pub(crate) fn manual(global: bool, world: bool, auto: bool) -> bool {
    global || (world && !auto)
}

/// Test both margins immediately before each admission. Never cache a
/// positive sample. Retain at least 6 GiB free even on large machines.
pub(crate) fn safe(headroom: Option<(u64, u64)>) -> bool {
    headroom.is_some_and(|(commit, physical)| commit.min(physical) >= 6 * GIB)
}

#[cfg(test)]
mod tests {
    use super::*;
    const BASE: Policy = Policy {
        enabled: true, manual: false, logical: 24, ram_gib: Some(31),
        background: 4, requested: 4, steady: 4, initial: 9,
    };

    #[test]
    fn disabled_or_user_selected_is_unchanged() {
        assert_eq!(Policy { enabled: false, ..BASE }.select(), None);
        for global in [true,false] {
            for world in [true,false] {
                for auto in [true,false] {
                    let p = Policy { manual: manual(global,world,auto), ..BASE };
                    assert_eq!(p.select().is_some(), !global && (!world || auto));
                }
            }
        }
    }

    #[test]
    fn decline_small_or_unknown_machines_and_existing_reserve() {
        for p in [
            Policy { logical: 15, ..BASE }, Policy { ram_gib: None, ..BASE },
            Policy { ram_gib: Some(29), ..BASE }, Policy { requested: 5, ..BASE },
            Policy { background: 2, requested: 2, ..BASE }, Policy { steady: 3, ..BASE },
            Policy { initial: 4, ..BASE },
        ] { assert_eq!(p.select(), None); }
    }

    #[test]
    fn at_most_one_extra_and_never_a_recovery_thread() {
        for initial in 1..=32 {
            for steady in 1..=initial {
                for cap in 1..=32 {
                    let p = Policy { initial, steady, background: cap, requested: cap, ..BASE };
                    if let Some(extra) = p.select() {
                        assert_eq!(extra.index, cap);
                        let kept = steady.max(extra.index + 1);
                        assert!(kept <= initial && kept <= steady + 1);
                        assert_eq!(extra.retained, kept > steady);
                        assert!(extra.isolated(false, false));
                        assert!(!extra.isolated(true, true));
                        assert_eq!(extra.isolated(true, false), kept > steady);
                    }
                }
            }
        }
    }

    #[test]
    fn idle_slot_reused_and_later_fences_remain_capped() {
        let retired = BASE.select().unwrap();
        assert_eq!(retired.index, 4);
        assert!(retired.isolated(true, false));
        let parked = Policy { steady: 8, ..BASE }.select().unwrap();
        assert!(!parked.isolated(true, false));
        assert!(parked.isolated(false, false));
    }

    #[test]
    fn fresh_memory_required_for_each_request() {
        for n in [None, Some((6 * GIB - 1, 24 * GIB)), Some((24 * GIB, 6 * GIB - 1))] {
            assert!(safe(Some((6 * GIB, 6 * GIB))));
            assert!(!safe(n));
        }
    }
}
