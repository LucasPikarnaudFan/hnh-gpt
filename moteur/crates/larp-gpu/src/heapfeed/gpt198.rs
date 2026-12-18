//! Keep a short run of already-blocked snapshots together. A successful
//! direct write still needs the original post-flush permission check.
use std::sync::{
    OnceLock,
    atomic::{AtomicU64, Ordering::Relaxed},
};
const LIMIT: usize = 128;
pub(super) fn enabled() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    !cfg!(feature = "diagnostics")
        && *ON.get_or_init(|| std::env::var("HNH_GPT_198_BATCH").as_deref() == Ok("1"))
}
#[inline]
fn hold(on: bool, n: usize, bytes: usize, coalesce: bool, may: impl FnOnce() -> bool) -> bool {
    on && (1..LIMIT).contains(&n) && (1..=super::SMALL_MAX).contains(&bytes) && coalesce && !may()
}
#[inline]
pub(super) fn blocked(n: usize, from: usize, to: usize) -> bool {
    n != 0
        && enabled()
        && hold(true, n, to - from, super::coalesce_on(), || {
            super::direct::may(from, to)
        })
}
// Plans, not executed DMA operations. Retries after staging allocation can
// contribute again. Only count multi-write plans, off the single-write path.
static PLANS: AtomicU64 = AtomicU64::new(0);
static ENTRIES: AtomicU64 = AtomicU64::new(0);
static BLOCKS: AtomicU64 = AtomicU64::new(0);
pub(super) fn plan(entries: usize, blocks: usize) {
    if entries > 1 && enabled() {
        PLANS.fetch_add(1, Relaxed);
        ENTRIES.fetch_add(entries as u64, Relaxed);
        BLOCKS.fetch_add(blocks as u64, Relaxed);
    }
}
pub(crate) fn report() {
    if enabled() {
        tracing::info!(
            "hnh gpt198 batch plans={} entries={} blocks={}",
            PLANS.load(Relaxed),
            ENTRIES.load(Relaxed),
            BLOCKS.load(Relaxed)
        );
    }
}
#[cfg(test)]
mod tests {
    use super::super::{
        MAX_SPAN_BYTES, SMALL_MAX, SmallWrite, assemble_block, coalesce_spans_into,
    };
    use super::*;
    #[test]
    fn hold_does_not_grant_direct_or_change_other_paths() {
        for n in 0..=LIMIT + 2 {
            for len in [0, 1, SMALL_MAX, SMALL_MAX + 1] {
                for on in [false, true] {
                    for merge in [false, true] {
                        for permission in [false, true] {
                            let mut checked = false;
                            let result = hold(on, n, len, merge, || {
                                checked = true;
                                permission
                            });
                            let eligible =
                                on && n > 0 && n < LIMIT && len > 0 && len <= SMALL_MAX && merge;
                            assert_eq!(checked, eligible);
                            assert_eq!(result, eligible && !permission);
                        }
                    }
                }
            }
        }
    }
    fn check(spans: &[(usize, usize)]) {
        let mut writes = Vec::new();
        let mut naive = vec![0xae; 131072];
        let mut actual = naive.clone();
        let mut scratch = Vec::new();
        for (i, &(a, len)) in spans.iter().enumerate() {
            writes.push(SmallWrite {
                at: a as u64,
                len: len as u32,
                scratch_off: scratch.len() as u32,
            });
            for j in 0..len {
                let b = (i * 127 + j * 53) as u8;
                scratch.push(b);
                naive[a + j] = b;
            }
        }
        let mut blocks = Vec::new();
        coalesce_spans_into(&mut writes, 0, &[], 0, MAX_SPAN_BYTES, 0, &mut blocks);
        let mut buf = Vec::new();
        for b in blocks {
            let group = &mut writes[b.first..b.first + b.count];
            assemble_block(b.start, b.end, group, &scratch, &mut buf, |_, _| {
                panic!("unwritten gap")
            });
            actual[b.start as usize..b.end as usize].copy_from_slice(&buf);
        }
        assert!(
            actual == naive,
            "chronology or gap mismatch, {} entries",
            spans.len()
        );
    }
    #[test]
    fn snapshots_chronology_and_holes() {
        check(&[(100, 1)]);
        check(&[
            (60, 10),
            (40, 20),
            (70, 10),
            (55, 12),
            (44, 12),
            (81, 16),
            (40, 20),
        ]);
        check(&[
            (65520, 32),
            (65536, 4096),
            (65536, 5),
            (69500, 100),
            (65535, 3),
        ]);
        check(&[(0, 1); LIMIT]);
    }
    #[test]
    fn many_unsorted_overlaps_match_reference() {
        let mut rng = 7u32;
        let mut rand = || {
            rng = rng.wrapping_mul(1664525).wrapping_add(1013904223);
            (rng >> 8) as usize
        };
        for n in 1..=LIMIT {
            let spans: Vec<_> = (0..n)
                .map(|_| (64000 + rand() % 4096, 1 + rand() % 256))
                .collect();
            check(&spans);
        }
    }
}
