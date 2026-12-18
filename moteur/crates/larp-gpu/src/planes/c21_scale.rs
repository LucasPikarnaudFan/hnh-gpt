//! C21 v1.9.21. Reuse an immutable plane pipeline inside its owning Pass.
//! No back buffer, descriptor, command list or current resource is cached.
//! Modes PLAIN and BLEND keep the original lookup and reference count.
use std::sync::OnceLock;

pub(crate) fn enabled() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| std::env::var("LARP_HNH_C21_DXGI_REUSE").as_deref() == Ok("1"))
}

#[inline]
pub(crate) fn eligible(
    dxgi: bool,
    generated: bool,
    warped: bool,
    capture: bool,
    format: i32,
) -> bool {
    dxgi && !generated && !warped && !capture && index(format).is_some()
}

/// Keys are exactly the swap formats accepted by Host::present. The
/// shader, scale mode, root signature and device lifetime belong to Pass.
fn index(format: i32) -> Option<usize> {
    match format {
        28 => Some(0), // R8G8B8A8_UNORM
        87 => Some(1), // B8G8R8A8_UNORM
        24 => Some(2), // R10G10B10A2_UNORM
        10 => Some(3), // R16G16B16A16_FLOAT
        _ => None,
    }
}

/// Only valid when neither warp path replaced the source. That exact
/// resource's GetDesc was already read for swap-chain selection.
#[inline]
pub(crate) fn dimensions(
    reuse: bool,
    source: [u32; 2],
    query: impl FnOnce() -> [u32; 2],
) -> [u32; 2] {
    if reuse { source } else { query() }
}

pub(super) struct Scaled<T>([OnceLock<Option<T>>; 4]);
impl<T> Scaled<T> {
    pub(super) fn new() -> Self {
        Self([const { OnceLock::new() }; 4])
    }
    /// Reuse the result of the original Pass::pipeline, including the
    /// existing negative cache. A new Pass never observes an old result.
    pub(super) fn get(&self, format: i32, load: impl FnOnce() -> Option<T>) -> Option<&T> {
        let item = &self.0[index(format)?];
        let mut reused = true;
        let found = item.get_or_init(|| {
            reused = false;
            load()
        });
        record(reused, found.is_some());
        found.as_ref()
    }
}

fn record(reused: bool, success: bool) {
    static LOG: OnceLock<bool> = OnceLock::new();
    if !*LOG.get_or_init(|| std::env::var("LARP_HNH_C21_TIMELINE").as_deref() == Ok("1")) {
        return;
    }
    thread_local! {
        static STATS: std::cell::Cell<[u64;3]> = const { std::cell::Cell::new([0;3]) };
    }
    let [calls, hits, ok] = STATS.get();
    let [calls, hits, ok] = [
        calls + 1,
        hits + u64::from(reused),
        ok + u64::from(reused && success),
    ];
    STATS.set([calls, hits, ok]);
    if calls == 1 || calls % 1024 == 0 {
        tracing::info!(
            calls,
            lookups_avoided = hits,
            pso_clones_avoided = ok,
            "hnh c21 DXGI scaled per-thread cumulative"
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;
    use std::sync::{
        Arc,
        atomic::{AtomicU32, Ordering::Relaxed},
    };

    #[test]
    fn c21_dxgi_paths_reject_other_owners() {
        for mask in 0..16 {
            let yes = |n| mask & n != 0;
            for format in [-1, 0, 9, 10, 23, 24, 27, 28, 29, 87, 90, 91, 100] {
                assert_eq!(
                    eligible(yes(1), yes(2), yes(4), yes(8), format),
                    mask == 1 && matches!(format, 10 | 24 | 28 | 87)
                );
            }
        }
        assert_eq!(
            dimensions(true, [2560, 1440], || panic!("redundant query")),
            [2560, 1440]
        );
        assert_eq!(
            dimensions(false, [2560, 1440], || [1920, 1080]),
            [1920, 1080]
        );
    }

    #[test]
    fn c21_dxgi_immutable_pso_one_clone_per_format_and_owner() {
        struct Counted<'a> {
            clones: &'a Cell<usize>,
            fmt: i32,
        }
        impl Clone for Counted<'_> {
            fn clone(&self) -> Self {
                self.clones.set(self.clones.get() + 1);
                Self {
                    clones: self.clones,
                    fmt: self.fmt,
                }
            }
        }
        let clones = Cell::new(0);
        let fresh = || Scaled::new();
        let cache = fresh();
        for n in 0..16_362 {
            let fmt = [28, 87, 24, 10][n % 4];
            let entry = Counted {
                clones: &clones,
                fmt,
            };
            assert_eq!(cache.get(fmt, || Some(entry.clone())).unwrap().fmt, fmt);
        }
        assert_eq!(clones.get(), 4);
        let other = fresh();
        assert_eq!(
            other
                .get(28, || Some(
                    Counted {
                        clones: &clones,
                        fmt: 28
                    }
                    .clone()
                ))
                .unwrap()
                .fmt,
            28
        );
        assert_eq!(clones.get(), 5);
    }

    #[test]
    fn c21_dxgi_cached_failure_and_unrecognized_format() {
        let cache = Scaled::<u64>::new();
        assert!(cache.get(28, || None).is_none());
        assert!(cache.get(28, || panic!("negative cache lost")).is_none());
        assert!(cache.get(999, || panic!("invalid format")).is_none());
        assert_eq!(cache.get(87, || Some(23)), Some(&23));
    }

    #[test]
    fn c21_dxgi_one_initializer_even_if_raced() {
        let cache = Arc::new(Scaled::new());
        let loads = AtomicU32::new(0);
        std::thread::scope(|s| {
            for _ in 0..4 {
                s.spawn(|| {
                    for _ in 0..500 {
                        assert_eq!(
                            cache.get(28, || {
                                loads.fetch_add(1, Relaxed);
                                Some(9)
                            }),
                            Some(&9)
                        );
                    }
                });
            }
        });
        assert_eq!(loads.load(Relaxed), 1);
    }
}
