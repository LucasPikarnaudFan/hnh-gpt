//! B8 experiment on tiny, already published uploads. Never consumes a gate.
//! The existing planner determines the final bytes for both paths.
use std::sync::{
    OnceLock,
    atomic::{AtomicU64, Ordering::Relaxed},
};

const MIN: u64 = 256;
const MAX: u64 = 16_384;
const MAX_BYTES: u64 = 4 * 1024 * 1024;
static STATS: [AtomicU64; 6] = [const { AtomicU64::new(0) }; 6];
pub(super) fn enabled() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| std::env::var("HNH_GPT_1916_PACK").as_deref() == Ok("1"))
}
pub(super) fn ready(n: usize, gate: bool) -> bool {
    STATS[0].fetch_add(1, Relaxed);
    if gate {
        STATS[1].fetch_add(1, Relaxed);
        return false;
    }
    (MIN..=MAX).contains(&(n as u64))
}
pub(super) fn small(n: usize, lens: impl Iterator<Item = u64>) -> bool {
    let mut bytes = 0u64;
    for len in lens {
        if len == 0 || len > 16_384 || len % 4 != 0 {
            return false;
        }
        bytes += len;
        if bytes > MAX_BYTES {
            return false;
        }
    }
    bytes > 0 && bytes <= (n as u64) * 1024
}
pub(super) fn dense(count: u64, bytes: u64, groups: usize) -> bool {
    (MIN..=MAX).contains(&count)
        && (1..=8).contains(&groups)
        && count >= 128 * groups as u64
        && (1..=MAX_BYTES).contains(&bytes)
        && bytes <= count * 1024
}
pub(super) fn sent(n: u64, bytes: u64, groups: usize) {
    for (counter, value) in STATS[2..].iter().zip([1, n, bytes, groups as u64]) {
        counter.fetch_add(value, Relaxed);
    }
}
pub(super) fn report() {
    if enabled() && !super::heap_scatter_on() {
        let v = STATS.each_ref().map(|c| c.swap(0, Relaxed));
        if v[0] != 0 || v[2] != 0 {
            tracing::info!(
                "hnh gpt1916 pack batches={} gated={} sent={} regions={} bytes={} groups={}",
                v[0],
                v[1],
                v[2],
                v[3],
                v[4],
                v[5]
            );
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn gpt1916_gate_preempts_all_sizes() {
        for n in [0, 64, 255, 256, 2048, 16_384, 16_385, usize::MAX] {
            assert!(!ready(n, true));
            assert_eq!(ready(n, false), (256..=16_384).contains(&n));
        }
    }
    #[test]
    fn gpt1916_reject_large_unaligned_and_sparse() {
        assert!(small(2048, std::iter::repeat_n(448, 2048)));
        for len in [0, 127, 1028, 16_388, u64::MAX] {
            assert!(!small(256, std::iter::repeat_n(len, 256)));
        }
        assert!(!small(8192, std::iter::repeat_n(1024, 8192)));
        assert!(dense(1024, 1024 * 448, 8));
        assert!(!dense(1023, 1023 * 448, 8));
        assert!(!dense(256, 256 * 1028, 1));
        assert!(!dense(256, 256 * 448, 0));
        assert!(!dense(4096, 4096 * 448, 9));
    }
    #[test]
    fn gpt1916_overlapping_sources_final_bytes_and_holes() {
        use super::super::{
            CopyClass,
            copy_stream::{Upload, prepare},
        };
        let mut writes = Vec::new();
        let mut expect = vec![0u8; 32768];
        for i in 0..1536usize {
            let from = 1 + i % 3;
            let at = if i < 1024 {
                i * 32
            } else {
                ((i * 3) % 1024) * 32 + 4
            };
            let len = if i < 1024 { 24 } else { 8 };
            let off = i * 32;
            for k in 0..len {
                expect[at + k] = ((from * 131 + off + k) % 251) as u8;
            }
            writes.push((from, at, off, len));
        }
        let read = |i: usize| {
            let (from, at, off, len) = writes[i];
            Upload {
                to: 77,
                from,
                at: at as u64,
                offset: off as u64,
                len: len as u64,
                class: CopyClass::Heap as usize,
            }
        };
        let mut regions = vec![];
        prepare(writes.len(), read).emit(read, |i, a, b, l| {
            regions.push((writes[i].0, a as usize, b as usize, l as usize))
        });
        assert!(dense(
            regions.len() as u64,
            regions.iter().map(|x| x.3 as u64).sum(),
            3
        ));
        regions.sort_unstable_by_key(|r| r.0);
        let mut got = vec![0u8; 32768];
        let mut used = vec![false; 32768];
        for (f, a, b, l) in regions {
            assert_eq!((a | b | l) & 3, 0);
            for k in 0..l {
                assert!(!used[a + k]);
                used[a + k] = true;
                got[a + k] = ((f * 131 + b + k) % 251) as u8;
            }
        }
        assert_eq!(expect, got);
    }
}
