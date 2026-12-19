//! C33 PC. Pace only the optional early maintenance, with an exact
//! fixed-size sparse heap index. No modification of a resource or desired LOD.
use std::sync::{
    OnceLock,
    atomic::{AtomicU64, Ordering::Relaxed},
};

pub(super) fn enabled() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| {
        std::env::var("LARP_HNH_C33_STREAM").as_deref() == Ok("1")
            && std::env::var_os("LARP_COMPACT_TEXTURES").is_none()
            && std::env::var("LARP_HNH_COMPACT_9GIO").as_deref() != Ok("1")
    })
}

const GIB: u64 = 1 << 30;
static TICKS: AtomicU64 = AtomicU64::new(0);
static SCANNED: AtomicU64 = AtomicU64::new(0);
pub(super) fn counters() -> [u64; 2] {
    let runs = SCANNED.load(Relaxed);
    [TICKS.load(Relaxed).saturating_sub(runs), runs]
}

// Let the original path run untouched on small cards, any real pressure,
// a missing budget, a tighter custom target or an early placement spill.
// Existing preflight samples these early attempts every eighth frame.
fn period(budget: u64, used: u64, normal: u64, goal: u64) -> u64 {
    if budget < 12 * GIB
        || budget.saturating_sub(used) < 3 * GIB
        || used >= normal
        || goal < 10 * GIB
    {
        return 1;
    }
    if used < goal { 32 } else { 16 }
}
pub(super) fn defer(budget: u64, used: u64, normal: u64, goal: u64) -> bool {
    let n = period(budget, used, normal, goal);
    if n == 1 {
        return false;
    }
    // Count eligible passes, not absolute frames. Intermittent workloads
    // must not miss every opportunity through an unlucky frame phase.
    let run = TICKS.fetch_add(1, Relaxed) % (n / 8) == 0;
    if run {
        SCANNED.fetch_add(1, Relaxed);
    }
    !run
}

// An index is built before acquiring the mip lock, never allocated in it.
// IDs are arbitrary including zero. A collision never substitutes an ID.
// At most 64 distinct IDs in 128 buckets, with linear fallback otherwise.
pub(super) struct Ranks<'a> {
    ids: &'a [u64],
    table: Option<[u8; 128]>,
}
impl<'a> Ranks<'a> {
    #[inline]
    fn bucket(key: u64) -> usize {
        (key.wrapping_mul(0x9E3779B97F4A7C15) >> 57) as usize
    }
    pub(super) fn new(ids: &'a [u64], active: bool) -> Self {
        if !active || !(8..=64).contains(&ids.len()) {
            return Self { ids, table: None };
        }
        let mut table = [u8::MAX; 128];
        for (i, &id) in ids.iter().enumerate() {
            let mut j = Self::bucket(id);
            while table[j] != u8::MAX && ids[table[j] as usize] != id {
                j = (j + 1) & 127;
            }
            if table[j] == u8::MAX {
                table[j] = i as u8;
            }
        }
        Self {
            ids,
            table: Some(table),
        }
    }
    #[inline]
    pub(super) fn find(&self, key: u64) -> Option<usize> {
        let Some(table) = &self.table else {
            return self.ids.iter().position(|&id| id == key);
        };
        let mut j = Self::bucket(key);
        loop {
            let at = table[j];
            if at == u8::MAX {
                return None;
            }
            if self.ids[at as usize] == key {
                return Some(at as usize);
            }
            j = (j + 1) & 127;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn c33_stream_preserves_real_pressure() {
        let normal = 12 * GIB;
        let goal = 10 * GIB;
        for (budget, used, cap, soft) in [
            (0, 0, normal, goal),
            (11 * GIB, 8 * GIB, normal, goal),
            (13 * GIB, 10 * GIB + 1, normal, goal),
            (16 * GIB, normal, normal, goal),
            (16 * GIB, 9 * GIB, normal, 9 * GIB),
            (16 * GIB, 9 * GIB, 0, goal),
            (16 * GIB, u64::MAX, normal, goal),
        ] {
            assert_eq!(period(budget, used, cap, soft), 1);
        }
        assert_eq!(period(15 * GIB, goal - 1, normal, goal), 32);
        assert_eq!(period(15 * GIB, goal, normal, goal), 16);
        assert_eq!(period(15 * GIB, normal - 1, normal, goal), 16);
    }
    #[test]
    fn c33_stream_does_not_starve_steady_scans() {
        for (used, allowed) in [(9 * GIB, 8), (10 * GIB, 16), (12 * GIB, 32)] {
            let kept = (0..32)
                .filter(|_| !defer(15 * GIB, used, 12 * GIB, 10 * GIB))
                .count();
            assert_eq!(kept, allowed);
        }
    }
    #[test]
    fn c33_stream_rank_is_exact_for_all_input_sizes() {
        let mut x = 3u64;
        for n in 0..=96 {
            let ids: Vec<_> = (0..n)
                .map(|i| {
                    x = x.wrapping_mul(6364136223846793005).wrapping_add(1);
                    match i % 11 {
                        0 => 0,
                        1 => u64::MAX,
                        2 => 9,
                        _ => x & !4095,
                    }
                })
                .collect();
            for active in [false, true] {
                let r = Ranks::new(&ids, active);
                for k in ids.iter().copied().chain(0..200u64) {
                    assert_eq!(r.find(k), ids.iter().position(|&h| h == k));
                }
            }
        }
    }
    #[test]
    fn c33_stream_all_collisions_wrap_without_alias() {
        let ids: Vec<u64> = (0..)
            .filter(|&i| Ranks::bucket(i) == 127)
            .take(65)
            .collect();
        let r = Ranks::new(&ids[..64], true);
        for (i, &v) in ids.iter().enumerate() {
            assert_eq!(r.find(v), (i < 64).then_some(i));
        }
    }
}
