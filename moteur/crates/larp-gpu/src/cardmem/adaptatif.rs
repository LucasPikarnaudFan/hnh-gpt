//! GPT. Soft limits affect only the texture cache and the search for spare space.
//! Never change the title's streaming pool, its LODs, or DXGI's placement budget.
use std::sync::{
    OnceLock,
    atomic::{AtomicU64, Ordering::Relaxed},
};

const M: u64 = 1 << 20;
const G: u64 = 1024 * M;
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Policy {
    Classic,
    Auto,
    Eco,
}

pub(crate) fn policy() -> Policy {
    static MODE: OnceLock<Policy> = OnceLock::new();
    *MODE.get_or_init(|| match std::env::var("LARP_HNH_VRAM").as_deref() {
        Ok("auto") => Policy::Auto,
        Ok("eco") => Policy::Eco,
        _ => Policy::Classic,
    })
}

pub(crate) fn ram() -> bool {
    static MODE: OnceLock<bool> = OnceLock::new();
    *MODE.get_or_init(|| std::env::var("LARP_HNH_RAM_TAS").as_deref() == Ok("1"))
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct Plan {
    pub(crate) goal: u64,
    pub(crate) scan: u64,
    pub(crate) block: u64,
    cap: u64,
    pinched: u64,
}

// Work from the actual adapter's rolling local budget, which already
// reflects other applications. No model-name assumptions or second DXGI query.
pub(crate) fn plan(mode: Policy, budget: u64, target: u64, effects: bool) -> Option<Plan> {
    if mode == Policy::Classic || budget == 0 || target == 0 {
        return None;
    }
    let (block, normal, low) = if budget < 9 * G {
        (32, 192, 96)
    } else if budget < 12 * G {
        (32, 320, 160)
    } else if budget < 18 * G {
        (64, 448, 256)
    } else {
        (64, 512, 320)
    };
    let eco = mode == Policy::Eco;
    let margin = (budget / 20).clamp(256 * M, 768 * M) + if effects { 256 * M } else { 0 };
    let goal = target
        .min(budget.saturating_sub(margin))
        .min(if eco { 9 * G } else { 10 * G });
    Some(Plan {
        goal,
        scan: goal.saturating_sub((budget / 20).clamp(256 * M, 768 * M)),
        block: if eco { 32 * M } else { block * M },
        cap: if eco { low * M } else { normal * M },
        pinched: if eco { 96 * M } else { low * M },
    })
}

// Per Store, already serialized by the existing cache lock. Reduce gradually
// to avoid a mass eviction. Recovery requires sustained headroom.
#[derive(Default)]
pub(crate) struct Cache {
    tight: bool,
    clear: u16,
    roomy: u16,
    boosted: bool,
    last: Option<u64>,
}
static LIMIT: AtomicU64 = AtomicU64::new(0);
static REDUCED: AtomicU64 = AtomicU64::new(0);
impl Cache {
    // Opt in only on the two upper Auto tiers. The manual mip cap bypasses
    // this function entirely. Wait for 120 good samples before expanding.
    // Keep an extra 640 MiB of hysteresis so growing the cache by <=320 MiB
    // cannot itself trigger an immediate reversal. Existing ramps apply.
    pub(crate) fn for_mips(&mut self, mut p: Plan, used: u64, native: u64, reserve: bool) -> u64 {
        let eligible = reserve && p.cap >= 448 * M && p.goal >= 10 * G && native >= 448 * M;
        if !eligible || self.tight || used >= p.scan {
            self.boosted = false;
            self.roomy = 0;
        } else if !self.boosted {
            if used.saturating_add(640 * M) <= p.scan {
                self.roomy += 1;
                self.boosted = self.roomy >= 120;
            } else {
                self.roomy = 0;
            }
        }
        if self.boosted {
            p.cap = 768 * M;
        }
        // Keep the original +/-4/8 MiB ramps when leaving the extra band.
        // On a change of hardware tier honour the smaller hard cap at once.
        self.adjust(p, used, if eligible { 768 * M } else { native })
    }

    pub(crate) fn adjust(&mut self, p: Plan, used: u64, original: u64) -> u64 {
        if used >= p.goal {
            self.tight = true;
            self.clear = 0;
        } else if self.tight && used < p.scan {
            self.clear += 1;
            if self.clear >= 180 {
                self.tight = false;
                self.clear = 0;
            }
        } else {
            self.clear = 0;
        }
        let desired = original.min(if self.tight { p.pinched } else { p.cap });
        let limit = match self.last {
            Some(old) if desired < old => desired.max(old.saturating_sub(8 * M)).min(original),
            Some(old) => desired.min(old.saturating_add(4 * M)),
            None => desired,
        };
        self.last = Some(limit);
        LIMIT.store(limit, Relaxed);
        REDUCED.store(self.tight as u64, Relaxed);
        limit
    }
}

pub(crate) fn line(p: Option<Plan>) -> String {
    p.map_or_else(String::new, |p| {
        format!(
            "; hnh vram soft_mib={} scan_mib={} kept_limit_mib={} reduced={}",
            p.goal / M,
            p.scan / M,
            LIMIT.load(Relaxed) / M,
            REDUCED.load(Relaxed)
        )
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn no_guess_when_blind() {
        assert!(plan(Policy::Auto, 0, 9 * G, false).is_none());
        assert!(plan(Policy::Classic, 14 * G, 13 * G, true).is_none());
        assert!(plan(Policy::Eco, G, 0, false).is_none());
    }
    #[test]
    fn all_budgets_and_effects() {
        for b in (1..=32768).step_by(23) {
            let b = b * M;
            let t = b.saturating_sub(160 * M);
            if t == 0 {
                continue;
            }
            let a = plan(Policy::Auto, b, t, false).unwrap();
            let e = plan(Policy::Eco, b, t, false).unwrap();
            let f = plan(Policy::Auto, b, t, true).unwrap();
            assert!(a.goal <= t && a.goal <= 10 * G && a.scan <= a.goal);
            assert!(f.goal <= a.goal && e.goal <= a.goal && e.cap <= a.cap);
            assert!(e.pinched <= e.cap && a.pinched <= a.cap);
            assert!(a.block == 32 * M || a.block == 64 * M);
        }
    }
    #[test]
    fn pressure_drops_smoothly_recovers_slowly() {
        let p = plan(Policy::Auto, 15209 * M, 14733 * M, false).unwrap();
        let mut c = Cache::default();
        assert_eq!(c.adjust(p, 8 * G, 512 * M), 448 * M);
        assert_eq!(c.adjust(p, 11 * G, 512 * M), 440 * M);
        for _ in 0..30 {
            c.adjust(p, 11 * G, 512 * M);
        }
        for _ in 0..179 {
            assert_eq!(c.adjust(p, 8 * G, 512 * M), 256 * M);
        }
        assert_eq!(c.adjust(p, p.scan, 512 * M), 256 * M);
        for _ in 0..179 {
            assert_eq!(c.adjust(p, 8 * G, 512 * M), 256 * M);
        }
        assert_eq!(c.adjust(p, 8 * G, 512 * M), 260 * M);
        assert_eq!(c.adjust(p, 8 * G, 64 * M), 64 * M);
    }
    #[test]
    fn mip_reserve_is_opt_in_bounded_and_reversible() {
        let p = plan(Policy::Auto, 15209 * M, 14733 * M, false).unwrap();
        let run = |c: &mut Cache, used| c.for_mips(p, used, 512 * M, true);
        let mut c = Cache::default();
        for _ in 0..119 { assert_eq!(run(&mut c, 8 * G), 448 * M); }
        assert_eq!(run(&mut c, p.scan - 639 * M), 448 * M);
        for _ in 0..119 { assert_eq!(run(&mut c, 8 * G), 448 * M); }
        assert_eq!(run(&mut c, 8 * G), 452 * M);
        for _ in 0..100 { run(&mut c, 8 * G); }
        assert_eq!(run(&mut c, p.scan - M), 768 * M);
        assert_eq!(run(&mut c, p.scan), 760 * M);
        for _ in 0..64 { run(&mut c, p.scan); }
        assert_eq!(run(&mut c, p.scan), 448 * M);
        for _ in 0..64 { run(&mut c, p.goal); }
        assert_eq!(run(&mut c, p.goal), 256 * M);
        for (mode, budget, reserve, cap) in [
            (Policy::Auto, 15209, false, 448), (Policy::Eco, 15209, true, 256),
            (Policy::Auto, 11000, true, 320), (Policy::Auto, 7800, true, 192),
        ] {
            let p = plan(mode, budget * M, (budget - 500) * M, false).unwrap();
            let mut c = Cache::default();
            for _ in 0..500 { assert_eq!(c.for_mips(p, 0, 512 * M, reserve), cap * M); }
        }
    }

    #[test]
    fn changing_card_budgets_never_increase_native_limit() {
        let mut c = Cache::default();
        for mb in [15209, 11000, 7400, 5200, 11000, 15209, 22500] {
            let p = plan(Policy::Auto, mb * M, (mb - 500) * M, true).unwrap();
            let native = ((mb - 500) * M / 24).clamp(128 * M, 512 * M);
            for used in [0, mb * M, u64::MAX] {
                assert!(c.adjust(p, used, native) <= native);
            }
            println!(
                "budget {mb} MiB + effects, soft {} MiB, block {} MiB, cache {}..{} MiB",
                p.goal / M,
                p.block / M,
                p.pinched / M,
                p.cap / M
            );
        }
    }
}
