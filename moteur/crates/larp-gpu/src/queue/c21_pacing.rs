//! C21. One outstanding present at most. Keep FIFO ordering, release semantics
//! and the existing Reflex hand-off. No sleeping or additional queue depth.
//! The policy only uses *completed* frame counters, never a partial draw count.
use std::sync::{Mutex, OnceLock};
use std::time::Instant;

#[derive(Default)]
struct Policy {
    streak: u8,
    budget: u8,
    rest: u8,
    previous: Option<u64>,
    samples: u64,
    deferred: u64,
    retreats: u64,
    stalls_us: u64,
}

impl Policy {
    fn reset(&mut self, rest: u8) {
        self.streak = 0;
        self.budget = 0;
        self.rest = self.rest.max(rest);
    }
    fn choose(&mut self, safe: bool, busy: bool) -> bool {
        if !safe {
            self.reset(8);
            return false;
        }
        if self.rest != 0 {
            self.rest -= 1;
            return false;
        }
        if !busy || self.budget == 0 {
            return false;
        }
        self.budget -= 1;
        self.deferred += 1;
        true
    }
    fn finish(&mut self, total: u64, drain_us: Option<u64>) {
        self.samples += 1;
        let delta = self
            .previous
            .replace(total)
            .and_then(|n| total.checked_sub(n));
        if !matches!(delta, Some(8000..)) {
            self.reset(0);
            return;
        }
        // Three consecutive direct drains in the target range. A long hitch
        // does not qualify as sustained load. Re-probe after 48 eligible frames.
        if let Some(us) = drain_us {
            if self.rest == 0 && (2000..=8000).contains(&us) {
                self.streak += 1;
                if self.streak >= 3 {
                    self.budget = 48;
                    self.streak = 0;
                }
            } else {
                self.reset(0);
            }
        }
    }
    fn stall(&mut self, us: u64) {
        self.stalls_us = self.stalls_us.saturating_add(us);
        if us >= 2000 {
            self.retreats += 1;
            self.reset(90);
        }
    }
}

fn state() -> std::sync::MutexGuard<'static, Policy> {
    static POLICY: OnceLock<Mutex<Policy>> = OnceLock::new();
    POLICY
        .get_or_init(Default::default)
        .lock()
        .unwrap_or_else(|e| e.into_inner())
}

pub(crate) fn enabled() -> bool {
    static ENABLE: OnceLock<bool> = OnceLock::new();
    *ENABLE.get_or_init(|| {
        let is = |k: &str, value: &str| std::env::var(k).as_deref() == Ok(value);
        is("LARP_HNH_C21_PACING", "1")
            && is("HNH_GPT_C21_SCHEMA", "1")
            && is("HNH_GPT_C21_ROUTE", "dxgi")
            && !is("HNH_GPT_1918_VULKAN", "1")
            && !crate::cadence_gpt::force_direct()
            && crate::cadence_gpt::trial()
    })
}

pub(super) fn choose(safe: bool) -> bool {
    if !enabled() {
        return safe;
    }
    let busy = crate::submitahead::busy();
    let sl = crate::streamline::active();
    state().choose(safe && sl, busy)
}
pub(crate) fn begin() -> Option<Instant> {
    enabled().then(Instant::now)
}
pub(crate) fn stall(start: Option<Instant>) {
    if let Some(t) = start {
        let us = t.elapsed().as_micros() as u64;
        state().stall(us);
    }
}
pub(super) fn finish(draws: u64, drain_us: Option<u64>) {
    if !enabled() {
        return;
    }
    let mut p = state();
    p.finish(draws, drain_us);
    if p.samples.is_multiple_of(256) {
        let snapshot = (p.samples, p.deferred, p.retreats, p.stalls_us);
        drop(p);
        tracing::info!(
            "hnh c21 pacing frames={} deferred={} retreats={} wait_before_us={}",
            snapshot.0,
            snapshot.1,
            snapshot.2,
            snapshot.3
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn armed() -> Policy {
        let mut p = Policy::default();
        for n in 1..=4 {
            assert!(!p.choose(true, true));
            p.finish(n * 8000, Some(3000));
        }
        assert_eq!(p.budget, 48);
        p
    }
    #[test]
    fn c21_only_dense_sustained() {
        let mut p = Policy::default();
        for (total, us) in [
            (0, 2000),
            (7999, 2000),
            (16000, 1999),
            (24000, 8001),
            (32000, 2500),
            (1, 3000),
        ] {
            p.finish(total, Some(us));
            assert!(!p.choose(true, true));
        }
    }
    #[test]
    fn c21_idle_and_switch() {
        let mut p = armed();
        assert!(!p.choose(true, false));
        assert!(p.choose(true, true));
        assert!(!p.choose(false, true));
        assert!(!p.choose(true, true));
        assert_eq!(p.budget, 0);
    }
    #[test]
    fn c21_recheck() {
        let mut p = armed();
        for n in 5..=52 {
            assert!(p.choose(true, true));
            p.finish(n * 8000, None);
        }
        assert!(!p.choose(true, true));
        assert_eq!(p.deferred, 48);
    }
    #[test]
    fn c21_stall_returns_to_direct() {
        let mut p = armed();
        p.stall(1999);
        assert!(p.choose(true, true));
        p.stall(2000);
        for n in 5..95 {
            assert!(!p.choose(true, true));
            p.finish(n * 9000, Some(3100));
        }
        assert_eq!(p.retreats, 1);
        assert_eq!(p.rest, 0);
        assert_eq!(p.budget, 0);
    }
    #[test]
    fn c21_light_scene_cancels() {
        let mut p = armed();
        p.finish(39999, None);
        assert!(!p.choose(true, true));
    }
}
