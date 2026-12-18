//! C22 hybrid output. A pair is accounted only when both WSI calls succeeded.
//! A successful WSI call does not constitute a measurement of panel scanout.
use std::sync::OnceLock;
use std::sync::atomic::{AtomicU64, AtomicU32, Ordering::Relaxed};

fn switches(values: [bool; 4]) -> bool {
    values.into_iter().all(|v| v)
}

pub(super) fn enabled() -> bool {
    static ENABLED: OnceLock<bool> = OnceLock::new();
    *ENABLED.get_or_init(|| switches([
        "LARP_HNH_C22_VK_FSR", "HNH_GPT_1918_VULKAN", "HNH_GPT_1919_IMAGE", "HNH_GPT_C21_SCHEMA"
    ].map(|v| std::env::var(v).as_deref() == Ok("1"))))
}

pub(super) fn compatible(provider: u32, extra: u32, fsr: bool, conflicting: bool) -> bool {
    matches!(provider, 0 | 2) && (extra == 1 || (fsr && extra == 0)) && !conflicting
}

#[derive(Default)]
pub(super) struct Pair {
    pending: bool,
}
impl Pair {
    pub(super) fn cancel(&mut self) -> bool {
        std::mem::take(&mut self.pending)
    }

    pub(super) fn record(&mut self, generated: bool, accepted: bool) -> bool {
        let complete = !generated && accepted && self.pending;
        self.pending = generated && accepted;
        complete
    }
}

pub(super) static INTERPOLATED: AtomicU64 = AtomicU64::new(0);
pub(super) static KEPT: AtomicU64 = AtomicU64::new(0);
pub(super) static PAIRS: AtomicU64 = AtomicU64::new(0);
pub(super) static REJECTED: AtomicU64 = AtomicU64::new(0);
pub(super) static SOURCE: AtomicU64 = AtomicU64::new(0);
pub(super) static WARMUP: AtomicU64 = AtomicU64::new(0);
pub(super) static CANCELLED: AtomicU64 = AtomicU64::new(0);
const IDLE: u32 = 0;
const COMPLETE: u32 = 1;
const ORIGINAL: u32 = 2;
const FAILED: u32 = 3;
static LAST: AtomicU32 = AtomicU32::new(IDLE);

pub(super) fn reset(pair: &mut Pair) {
    if pair.cancel() {
        CANCELLED.fetch_add(1, Relaxed);
    }
    LAST.store(IDLE, Relaxed);
}

pub(super) fn fallback() -> u64 {
    LAST.store(ORIGINAL, Relaxed);
    SOURCE.fetch_add(1, Relaxed) + 1
}

pub(super) fn rejected() -> u64 {
    LAST.store(FAILED, Relaxed);
    REJECTED.fetch_add(1, Relaxed) + 1
}

pub(super) fn complete() -> u64 {
    LAST.store(COMPLETE, Relaxed);
    PAIRS.fetch_add(1, Relaxed) + 1
}

pub(super) fn status(active: bool, ready: bool) -> String {
    let label = match (ready, active, LAST.load(Relaxed)) {
        (false, _, _) => "sortie Vulkan indisponible",
        (true, true, COMPLETE) => "derniere paire acceptee",
        (true, _, ORIGINAL) => "retour a la source",
        (true, _, FAILED) => "presentation refusee",
        _ => "en attente de confirmation",
    };
    format!("FSR x2 / Vulkan : {label}. Paires cumul. {}, refus {}, replis {}.",
        PAIRS.load(Relaxed), REJECTED.load(Relaxed), SOURCE.load(Relaxed))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn c22_requires_all_switches_and_only_fsr_x2_or_stop() {
        for mask in 0..16 {
            assert_eq!(switches([1, 2, 4, 8].map(|b| mask & b != 0)), mask == 15);
        }
        for g in 0..=3 {
            for n in 0..=3 {
                for running in [false, true] {
                    assert!(!compatible(g, n, running, true));
                    assert_eq!(compatible(g, n, running, false),
                        (g == 0 || g == 2) && (n == 1 || n == 0 && running));
                }
            }
        }
    }

    #[test]
    fn c22_only_adjacent_successes_form_a_pair_after_error_or_resize() {
        // Alphabet: failed generated, accepted generated, failed kept,
        // accepted kept, resize/reset. Verify every sequence of length 6.
        for mut seq in 0..15625 {
            let mut pair = Pair::default();
            let mut last = 4;
            for _ in 0..6 {
                let c = seq % 5;
                seq /= 5;
                if c == 4 {
                    assert_eq!(pair.cancel(), last == 1);
                } else {
                    assert_eq!(pair.record(c < 2, c % 2 == 1), last == 1 && c == 3);
                }
                last = c;
            }
        }
    }
}
