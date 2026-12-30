//! Immutable binding packets, shared through the translated stage's Plan.
//! Only constants and descriptor offsets are admitted. No caching of live
//! addresses, resource lifetime or descriptor contents between calls.
use larp_shader::{RootType, emit::UserData};
#[derive(Clone, Copy)]
struct Span {
    src: u32,
    dst: u8,
    slot: u8,
    len: u8, // len==0 is a table
}
pub(crate) struct Program(Box<[Span]>);
impl Program {
    /// HNH (`LARP_HNH_AVANCE`): where its spans lie, and their bytes.
    pub(crate) fn hnh_place(&self) -> (usize, usize) {
        (self.0.as_ptr() as usize, size_of_val(&*self.0))
    }
}
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
static DIRECT: AtomicU64 = AtomicU64::new(0);
pub(crate) fn direct_plans() -> u64 {
    DIRECT.load(Relaxed)
}
static TOTAL: AtomicU64 = AtomicU64::new(0);
static PACKED: AtomicU64 = AtomicU64::new(0);
static WORDS: AtomicU64 = AtomicU64::new(0);
static SPANS: AtomicU64 = AtomicU64::new(0);
pub(crate) fn stats() -> [u64; 4] {
    [
        TOTAL.load(Relaxed),
        PACKED.load(Relaxed),
        WORDS.load(Relaxed),
        SPANS.load(Relaxed),
    ]
}
impl Program {
    // Count plans on the creation path only, never on a draw.
    pub(crate) fn compiled(words: &[UserData], width: u32, enabled: bool) -> Option<Self> {
        if !enabled || words.is_empty() {
            return None;
        }
        let result = Self::build(words, width, true);
        TOTAL.fetch_add(1, Relaxed);
        if let Some(ref plan) = result {
            PACKED.fetch_add(1, Relaxed);
            if plan.direct_span(width as usize).is_some() {
                DIRECT.fetch_add(1, Relaxed);
            }
            WORDS.fetch_add(words.len() as u64, Relaxed);
            SPANS.fetch_add(plan.0.len() as u64, Relaxed);
        }
        result
    }
    pub(crate) fn build(words: &[UserData], width: u32, enabled: bool) -> Option<Self> {
        if !enabled || !(4..=64).contains(&width) || !(4..=64).contains(&words.len()) {
            return None;
        }
        let mut out: Vec<Span> = Vec::new();
        for w in words {
            if w.index >= width {
                return None;
            }
            let len = match w.root {
                RootType::Constants => {
                    if let Some(p) = out.last_mut()
                        && p.len != 0
                        && p.slot == w.slot
                        && p.src.checked_add(u32::from(p.len)) == Some(w.dword)
                        && u32::from(p.dst) + u32::from(p.len) == w.index
                    {
                        p.len += 1;
                        continue;
                    }
                    1
                }
                RootType::Table => 0,
                _ => return None,
            };
            out.push(Span {
                src: w.dword,
                dst: w.index as u8,
                slot: w.slot,
                len,
            });
        }
        // Reject fragmented plans dominated by isolated scalar reads.
        if words.len() - out.len() < 3 || out.len() * 2 > words.len() {
            return None;
        }
        Some(Self(out.into_boxed_slice()))
    }
    // Exactly one contiguous source and the whole destination. A hole,
    // a table, a duplicate or a missing tail goes through fill instead.
    #[inline]
    fn direct_span(&self, width: usize) -> Option<&Span> {
        let [s] = &*self.0 else { return None };
        (s.dst == 0 && s.len != 0 && usize::from(s.len) == width).then_some(s)
    }
    #[inline]
    pub(crate) fn direct<'a>(
        &self,
        width: usize,
        read: impl FnOnce(u8) -> Option<&'a [u32]>,
    ) -> Option<&'a [u32]> {
        let s = self.direct_span(width)?;
        let start = s.src as usize;
        read(s.slot)?.get(start..start.checked_add(width)?)
    }
    /// Read all sources from the current bind. Repeated destination writes
    /// retain program order, including explicit zeros past a short source.
    #[inline]
    pub(crate) fn fill<'a>(
        &self,
        dst: &mut [u32],
        mut constants: impl FnMut(u8) -> Option<&'a [u32]>,
        mut scalar: impl FnMut(u8, RootType, u32) -> u32,
    ) {
        for p in &self.0 {
            let i = usize::from(p.dst);
            let len = usize::from(p.len);
            if len == 0 {
                dst[i] = scalar(p.slot, RootType::Table, p.src);
                continue;
            }
            let target = &mut dst[i..i + len];
            if let Some(words) = constants(p.slot) {
                let source = words.get(p.src as usize..).unwrap_or_default();
                if source.len() >= len {
                    // Avoid a variable memcpy on the common short runs.
                    match len {
                        1 => target[0] = source[0],
                        2 => target[..2].copy_from_slice(&source[..2]),
                        3 => target[..3].copy_from_slice(&source[..3]),
                        4 => target[..4].copy_from_slice(&source[..4]),
                        8 => target[..8].copy_from_slice(&source[..8]),
                        16 => target[..16].copy_from_slice(&source[..16]),
                        _ => target.copy_from_slice(&source[..len]),
                    }
                } else {
                    target[..source.len()].copy_from_slice(source);
                    target[source.len()..].fill(0);
                }
            } else {
                for (j, word) in target.iter_mut().enumerate() {
                    *word = scalar(p.slot, RootType::Constants, p.src + j as u32)
                }
            }
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    fn c(i: u32, s: u8, d: u32) -> UserData {
        UserData {
            index: i,
            slot: s,
            dword: d,
            root: RootType::Constants,
        }
    }
    #[test]
    fn c32_binding_declines_unsupported_and_overflow() {
        let mut a: Vec<_> = (0..4).map(|k| c(k, 0, k)).collect();
        assert!(Program::build(&a, 4, true).is_some());
        assert!(Program::build(&a, 4, false).is_none());
        assert!(Program::build(&a, 3, true).is_none());
        assert!(Program::build(&a, 65, true).is_none());
        a.push(c(0, 0, u32::MAX));
        a.push(c(1, 0, 0));
        let p = Program::build(&a, 4, true).unwrap();
        let mut data = [9; 4];
        p.fill(&mut data, |_| Some(&[1, 2]), |_, _, _| panic!());
        assert_eq!(data, [0, 1, 0, 0]);
        a[5].root = RootType::Other(42);
        assert!(Program::build(&a, 4, true).is_none());
        a[5] = c(4, 1, 0);
        assert!(Program::build(&a, 4, true).is_none());
    }
    #[test]
    fn c32_binding_scalar_equivalence_with_aliases_and_fresh_state() {
        let mut seed = 43u32;
        let mut next = || {
            seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
            seed
        };
        let mut compared = 0;
        for _ in 0..8192 {
            if compared == 12288 {
                break;
            }
            let mut rows: Vec<_> = (0..6).map(|j| c(j, 0, j)).collect();
            for _ in 0..5 {
                let base = next() % 22;
                let slot = (next() % 5) as u8;
                let start = next() % 15;
                for d in 0..(1 + next() % 10) {
                    rows.push(c(base + d, slot, start + d));
                }
                rows.push(UserData {
                    index: next() % 32,
                    slot,
                    dword: next() % 8,
                    root: RootType::Table,
                });
            }
            let Some(plan) = Program::compiled(&rows, 32, true) else {
                continue;
            };
            for mode in 0..3 {
                let mut roots = vec![vec![]; 4];
                for v in &mut roots {
                    *v = (0..next() % 22).map(|_| next()).collect();
                }
                let scalar = |s: u8, r: RootType, d: u32| {
                    if r == RootType::Table {
                        mode + u32::from(s) * 100 + d
                    } else {
                        roots
                            .get(s as usize)
                            .and_then(|v| v.get(d as usize))
                            .copied()
                            .unwrap_or(0)
                    }
                };
                let mut a = [0u32; 32];
                let mut b = a;
                for u in &rows {
                    a[u.index as usize] = scalar(u.slot, u.root, u.dword);
                }
                plan.fill(
                    &mut b,
                    |s| roots.get(s as usize).map(|q| q.as_slice()),
                    scalar,
                );
                assert_eq!(a, b);
                compared += 1;
            }
        }
        assert_eq!(compared, 12288);
    }
}
/// Exact changed span, exclusive end. The caller guarantees equal lengths.
/// Check whole groups first, then locate the two boundary words precisely.
#[inline]
pub(crate) fn changed(old: &[u32], new: &[u32]) -> Option<(usize, usize)> {
    debug_assert_eq!(old.len(), new.len());
    let mut lo = 0;
    let mut end = new.len();
    while end - lo >= 8 && old[lo..lo + 8] == new[lo..lo + 8] {
        lo += 8;
    }
    while lo < end && old[lo] == new[lo] {
        lo += 1
    }
    if lo == end {
        return None;
    }
    while end - lo > 8 && old[end - 8..end] == new[end - 8..end] {
        end -= 8;
    }
    while end > lo + 1 && old[end - 1] == new[end - 1] {
        end -= 1
    }
    Some((lo, end))
}
#[cfg(test)]
mod transport {
    use super::*;
    fn c(i: u32, s: u8, d: u32) -> UserData {
        UserData {
            index: i,
            slot: s,
            dword: d,
            root: RootType::Constants,
        }
    }
    #[test]
    fn c32_pc_delivery_defends_boundaries() {
        assert_eq!(size_of::<Span>(), 8);
        let mut a: Vec<_> = (0..16).map(|i| c(i, 1, 2 + i)).collect();
        let data: [u32; 20] = std::array::from_fn(|i| i as u32);
        let make = |a: &[UserData], w| Program::build(a, w, true).unwrap();
        let plan = make(&a, 16);
        let got = plan.direct(16, |_| Some(&data)).unwrap();
        assert_eq!(got, &data[2..18]);
        assert_eq!(got.as_ptr(), data[2..18].as_ptr());
        for case in [None, Some(&data[..17])] {
            assert!(plan.direct(16, |_| case).is_none());
        }
        assert!(plan.direct(15, |_| Some(&data)).is_none());
        assert!(make(&a, 17).direct(17, |_| Some(&data)).is_none());
        a[15].index = 10;
        assert!(make(&a, 16).direct(16, |_| Some(&data)).is_none());
        a[15] = c(15, 1, 17);
        a[15].root = RootType::Table;
        assert!(make(&a, 16).direct(16, |_| Some(&data)).is_none());
        for v in &mut a[8..] {
            v.root = RootType::Constants;
            v.slot = 2;
        }
        assert!(make(&a, 16).direct(16, |_| Some(&data)).is_none());
    }
    #[test]
    fn c32_pc_delta_exact_on_all_endpoint_pairs() {
        let mut cases = 0;
        for len in 0..=96 {
            let a = vec![7u32; len];
            let mut b = a.clone();
            assert_eq!(changed(&a, &b), None);
            for lo in 0..len {
                for hi in lo..len {
                    b[lo] = 0x10007;
                    b[hi] = 3;
                    assert_eq!(changed(&a, &b), Some((lo, hi + 1)));
                    b[lo] = 7;
                    b[hi] = 7;
                    cases += 1;
                }
            }
        }
        assert_eq!(cases, 152096);
    }
}
