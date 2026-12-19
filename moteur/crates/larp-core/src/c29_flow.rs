//! C29 RC3. A shared policy and counters for independent handoffs.
//! Only the owner of the actual queue may move items or complete a fence.
//! This module never takes a queue lock and never retains payloads.
use std::sync::{
    OnceLock,
    atomic::{AtomicU64, AtomicUsize, Ordering},
};

const NAMES: [&str; 4] = ["UPLOAD", "RETURN", "STORAGE", "DISPATCH"];
const KEYS: [&str; 5] = [
    "LARP_HNH_C29_UPLOAD",
    "LARP_HNH_C29_RETURN",
    "LARP_HNH_C29_STORAGE",
    "LARP_HNH_C29_DISPATCH",
    "LARP_HNH_C29_FLOW",
];
const PREVIOUS: [&str; 16] = [
    "LARP_HNH_C29_PSO",
    "LARP_HNH_C29_THIN",
    "LARP_HNH_C29_MEMORY",
    "LARP_HNH_C29_FEED",
    "LARP_HNH_C29_IO",
    "LARP_HNH_C29_PREP",
    "LARP_HNH_C29_INDEX",
    "LARP_HNH_C29_QUEUE",
    "LARP_HNH_C29_PIPE",
    "LARP_HNH_C29_CACHE",
    "LARP_HNH_C29_STREAM",
    "LARP_HNH_C27_THIN_DRAIN",
    "LARP_HNH_C27_DRAIN",
    "LARP_HNH_C27_BOUND",
    "LARP_HNH_C27_PARTS",
    "LARP_HNH_C27_OWNER_FILTER",
];
fn select(mut get: impl FnMut(&str) -> Option<String>) -> u8 {
    let mut found = 0;
    for (i, key) in KEYS.iter().enumerate() {
        match get(key).as_deref() {
            Some("1") if found == 0 => found = if i == 4 { 15 } else { 1 << i },
            Some("" | "0" | "off") | None => (),
            _ => return 0,
        }
    }
    if found == 0
        || get("LARP_HNH_C26_SUBMIT").as_deref() != Some("cpu")
        || !matches!(get("LARP_HNH_C27_CPU_MASK").as_deref(), None | Some("63"))
        || PREVIOUS
            .iter()
            .any(|k| !matches!(get(k).as_deref(), None | Some("0" | "off" | "")))
    {
        return 0;
    }
    found
}
#[inline]
fn mask() -> u8 {
    static MASK: OnceLock<u8> = OnceLock::new();
    *MASK.get_or_init(|| select(|k| std::env::var_os(k).map(|s| s.to_string_lossy().into_owned())))
}
#[inline(always)]
fn lane(name: &str) -> Option<usize> {
    match name {
        "UPLOAD" => Some(0),
        "RETURN" => Some(1),
        "STORAGE" => Some(2),
        "DISPATCH" => Some(3),
        _ => None,
    }
}
#[inline]
pub fn active(name: &str) -> bool {
    let m = mask();
    m != 0 && lane(name).is_some_and(|i| m & (1 << i) != 0)
}

// Account locally by cache line. A new worker beyond 16 shares a stripe,
// not a queue. Only the existing reporting thread sums the columns.
#[repr(align(64))]
struct Stripe {
    seen: AtomicU64,
    avoided: AtomicU64,
}
impl Stripe {
    const fn new() -> Self {
        Self {
            seen: AtomicU64::new(0),
            avoided: AtomicU64::new(0),
        }
    }
    #[inline]
    fn add(&self, n: u64, saved: u64) {
        self.seen.fetch_add(n, Ordering::Relaxed);
        if saved != 0 {
            self.avoided.fetch_add(saved, Ordering::Release);
        }
    }
    fn totals(&self) -> (u64, u64) {
        let s = self.avoided.load(Ordering::Acquire);
        (self.seen.load(Ordering::Relaxed), s)
    }
}
const WIDTH: usize = 16;
static NEXT: AtomicUsize = AtomicUsize::new(0);
thread_local! {static SLOT:usize=NEXT.fetch_add(1,Ordering::Relaxed)%WIDTH;}
static COUNTS: [[Stripe; WIDTH]; 4] = [const { [const { Stripe::new() }; WIDTH] }; 4];
#[inline]
pub fn record(name: &str, candidates: u64, avoided: u64) {
    if candidates == 0 || avoided > candidates {
        return;
    }
    let Some(i) = lane(name) else { return };
    if mask() & (1 << i) != 0 {
        let j = SLOT.try_with(|s| *s).unwrap_or(0);
        COUNTS[i][j].add(candidates, avoided);
    }
}
fn sum(row: &[Stripe]) -> (u64, u64) {
    row.iter()
        .map(Stripe::totals)
        .fold((0, 0), |(a, b), (x, y)| (a + x, b + y))
}
pub fn report() {
    let m = mask();
    if m == 0 {
        return;
    }
    static FIRST: std::sync::Once = std::sync::Once::new();
    FIRST.call_once(|| {
        let mode = match m {
            1 => "upload",
            2 => "return",
            4 => "storage",
            8 => "dispatch",
            15 => "flow",
            _ => "unknown",
        };
        tracing::info!("hnh c29 route enabled={}", mode);
    });
    for (i, name) in NAMES.iter().enumerate() {
        if m & (1 << i) == 0 {
            continue;
        }
        let (seen, avoided) = sum(&COUNTS[i]);
        if seen != 0 {
            tracing::info!(
                "hnh c29 route cumulative lane={} seen={} avoided={}",
                name,
                seen,
                avoided
            );
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn c29_flow_exclusion() {
        for (i, k) in KEYS.iter().enumerate() {
            let mode = |other: &str, value: &str| {
                select(|s| {
                    if s == other {
                        Some(value.to_owned())
                    } else if s == *k {
                        Some("1".to_owned())
                    } else if s == "LARP_HNH_C26_SUBMIT" {
                        Some("cpu".to_owned())
                    } else {
                        None
                    }
                })
            };
            assert_eq!(mode("", ""), [1, 2, 4, 8, 15][i]);
            for other in KEYS.iter().chain(PREVIOUS.iter()).filter(|v| *v != k) {
                assert_eq!(mode(other, "1"), 0);
                assert_eq!(mode(other, "bogus"), 0);
            }
            assert_eq!(mode("LARP_HNH_C27_CPU_MASK", "12"), 0);
            assert_eq!(mode("LARP_HNH_C26_SUBMIT", "auto"), 0);
            assert_eq!(mode("LARP_HNH_C26_SUBMIT", "off"), 0);
            assert_eq!(mode(k, "0"), 0);
        }
    }
    #[test]
    fn c29_flow_concurrent_totals() {
        let r = [const { Stripe::new() }; 4];
        std::thread::scope(|s| {
            for i in 0..8 {
                let r = &r;
                s.spawn(move || {
                    for _ in 0..2048 {
                        r[i % 4].add(7, 4);
                    }
                });
            }
        });
        assert_eq!(sum(&r), (8 * 2048 * 7, 8 * 2048 * 4));
        assert_eq!(lane("OTHER"), None);
    }
    #[test]
    fn c29_flow_actual_profile() {
        let expected = std::env::var("HNH_RC3_EXPECT").unwrap_or_default();
        if expected.is_empty() {
            return;
        }
        for name in NAMES {
            assert_eq!(active(name), expected == "FLOW" || expected == name);
        }
        assert!(!active("FLOW"));
        record("UPLOAD", 3, 1);
        record("UPLOAD", 1, 2);
        if active("UPLOAD") {
            assert_eq!(sum(&COUNTS[0]), (3, 1));
        }
    }
}
