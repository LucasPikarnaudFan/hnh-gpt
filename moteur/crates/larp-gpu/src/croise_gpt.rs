//! Bench-only crossover. Keep the existing worker, FIFO, input and frame-generation checks.
//! Change only the decision for future presents and the priority of pending translations.
use std::sync::{
    OnceLock,
    atomic::{AtomicU8, Ordering},
};

// Four counterbalanced runs. Bit 0 authorises deferred present and bit 1 enables the sort.
// Each treatment appears once at each position. Every ordered pair occurs once inside a run.
const PLAN: [u8; 16] = [0, 1, 2, 3, 1, 3, 0, 2, 3, 2, 1, 0, 2, 0, 3, 1];
const WARM: u32 = 13;
const WIDTH: u32 = 4;
static MODE: AtomicU8 = AtomicU8::new(0);

pub(crate) fn enabled() -> bool {
    static SWITCH: OnceLock<bool> = OnceLock::new();
    *SWITCH.get_or_init(|| {
        [
            "LARP_HNH_GPT_CROISE",
            "LARP_HNH_SL_PRESENT",
            "LARP_HNH_FENETRE",
        ]
        .iter()
        .all(|v| std::env::var(v).as_deref() == Ok("1"))
    })
}

pub(crate) fn deferred(allowed: bool) -> bool {
    allowed && (!enabled() || MODE.load(Ordering::Acquire) & 1 != 0)
}
pub(crate) fn sort(fallback: bool) -> bool {
    if enabled() {
        MODE.load(Ordering::Acquire) & 2 != 0
    } else {
        fallback
    }
}
#[derive(Default)]
pub(crate) struct Experiment {
    count: u32,
    interrupted: bool,
}
fn mode_at(n: u32) -> u8 {
    if n < WARM {
        return 0;
    }
    PLAN.get(((n - WARM) / WIDTH) as usize)
        .copied()
        .unwrap_or(0)
}
impl Experiment {
    fn step(&mut self, world: bool) -> (u32, u8, bool, u8) {
        let n = self.count;
        let old = mode_at(n);
        if !world {
            if n > WARM {
                self.interrupted = true;
            }
            self.count = 0;
        } else if !self.interrupted {
            self.count = n.saturating_add(1);
        }
        let keep = world
            && !self.interrupted
            && n >= WARM
            && n < WARM + WIDTH * PLAN.len() as u32
            && !(n - WARM).is_multiple_of(WIDTH);
        (n, old, keep, mode_at(self.count))
    }
    pub(crate) fn report(&mut self, frames: u64, draws: u64) {
        if !enabled() {
            return;
        }
        let world = frames > 0 && draws >= frames.saturating_mul(1000);
        let (n, previous, keep, next) = self.step(world);
        let active = MODE.swap(next, Ordering::AcqRel);
        tracing::info!(
            "hnh crossover window={} mode={} next={} keep={} interrupted={} world={} mismatch={}",
            n,
            active,
            next,
            u8::from(keep),
            u8::from(self.interrupted),
            u8::from(world),
            u8::from(active != previous)
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn balanced() {
        let mut positions = [[0; 4]; 4];
        let mut edges = [[0; 4]; 4];
        for run in PLAN.chunks_exact(4) {
            for (p, &x) in run.iter().enumerate() {
                positions[p][x as usize] += 1;
            }
            for w in run.windows(2) {
                edges[w[0] as usize][w[1] as usize] += 1;
            }
        }
        assert_eq!(positions, [[1; 4]; 4]);
        for (i, row) in edges.iter().enumerate() {
            for (j, &v) in row.iter().enumerate() {
                assert_eq!(v, u8::from(i != j));
            }
        }
    }
    #[test]
    fn burn_in_and_transitions_are_excluded() {
        let mut p = Experiment::default();
        for _ in 0..50 {
            assert_eq!(p.step(false), (0, 0, false, 0));
        }
        let mut kept = [0; 4];
        let mut expected = 0;
        for i in 0..WARM + 4 * 16 {
            let (n, m, k, next) = p.step(true);
            assert_eq!(n, i);
            assert_eq!(m, expected);
            if i < WARM {
                assert!(!k);
                assert_eq!(m, 0);
            } else {
                assert_eq!(k, (i - WARM) % WIDTH != 0);
            }
            if k {
                kept[m as usize] += 1;
            }
            expected = next;
        }
        assert_eq!(kept, [12; 4]);
        assert_eq!(expected, 0);
        for _ in 0..20 {
            let (_, m, k, next) = p.step(true);
            assert_eq!((m, k, next), (0, false, 0));
        }
    }
    #[test]
    fn leave_world_aborts_and_restores_direct() {
        let mut p = Experiment::default();
        for _ in 0..WARM + 5 {
            p.step(true);
        }
        assert_eq!(p.step(false), (WARM + 5, 1, false, 0));
        assert!(p.interrupted);
        for _ in 0..100 {
            assert_eq!(p.step(true), (0, 0, false, 0));
        }
    }
    #[test]
    fn switch_off_preserves_existing_options() {
        assert!(!enabled());
        for v in [false, true] {
            assert_eq!(deferred(v), v);
            assert_eq!(sort(v), v);
        }
    }
}
