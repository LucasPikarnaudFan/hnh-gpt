//! Root data belongs to its command list. Short constants occupy the space
//! already reserved for the largest variant. Never retain a global arena.
const CAP: usize = 4;
#[derive(Debug, Clone, Default)]
pub(super) enum Root {
    #[default]
    None,
    Table(u64),
    Constants(Vec<u32>),
    Local([u32; CAP - 1], u8),
    Quad([u32; CAP]),
    View(u64, u64),
}
impl Root {
    #[inline]
    pub(super) fn words(&self) -> Option<&[u32]> {
        match self {
            Self::Constants(v) => Some(v),
            Self::Quad(v) => Some(v),
            Self::Local(v, n) => Some(&v[..*n as usize]),
            _ => None,
        }
    }
    #[inline]
    pub(super) fn write(&mut self, values: &[u32], at: usize, enabled: impl FnOnce() -> bool) {
        let end = at + values.len();
        match self {
            Self::Constants(v) => {
                // A fixed-width overwrite lets the compiler inline all 64
                // bytes. Keep any existing tail and never shorten the vector.
                if values.len() == 16 && end <= v.len() {
                    v[at..end].copy_from_slice(values);
                    return;
                }
                if v.len() < end {
                    v.resize(end, 0);
                }
                v[at..end].copy_from_slice(values);
            }
            Self::Quad(v) if end <= CAP => v[at..end].copy_from_slice(values),
            Self::Local(v, n) if end < CAP => {
                v[at..end].copy_from_slice(values);
                *n = (*n).max(end as u8);
            }
            Self::Local(v, n) if end == CAP => {
                let mut next = [0; CAP];
                next[..*n as usize].copy_from_slice(&v[..*n as usize]);
                next[at..end].copy_from_slice(values);
                *self = Self::Quad(next);
            }
            Self::Local(..) | Self::Quad(..) => {
                let mut next = vec![0; end];
                let prior = self.words().unwrap();
                next[..prior.len()].copy_from_slice(prior);
                next[at..end].copy_from_slice(values);
                *self = Self::Constants(next);
            }
            _ if end <= CAP && enabled() => {
                if end == CAP {
                    let mut local = [0u32; CAP];
                    local[at..end].copy_from_slice(values);
                    *self = Self::Quad(local);
                } else {
                    let mut local = [0u32; CAP - 1];
                    local[at..end].copy_from_slice(values);
                    *self = Self::Local(local, end as u8);
                }
            }
            _ => {
                let mut v = Vec::new();
                v.resize(end, 0);
                v[at..end].copy_from_slice(values);
                *self = Self::Constants(v);
            }
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn c32_size_never_enlarges_a_slot() {
        #[allow(dead_code)]
        enum Legacy {
            None,
            Table(u64),
            Constants(Vec<u32>),
            View(u64, u64),
        }
        assert!(size_of::<Root>() <= size_of::<Legacy>());
        assert!(align_of::<Root>() <= align_of::<Legacy>());
    }
    #[test]
    fn c32_fifth_word_spills_once_and_sixteen_word_updates_preserve_the_tail() {
        #[cfg(target_pointer_width = "64")]
        assert_eq!(size_of::<Root>(), 24);
        let mut r = Root::None;
        r.write(&[1, 2, 3, 4], 0, || true);
        assert!(matches!(r, Root::Quad(_)));
        r.write(&[5], 4, || panic!());
        assert!(matches!(r, Root::Constants(_)));
        assert_eq!(r.words().unwrap(), [1, 2, 3, 4, 5]);
        r.write(&[8], 23, || panic!());
        let ptr = r.words().unwrap().as_ptr();
        let old = r.clone();
        let mut expected = old.words().unwrap().to_vec();
        for i in 0..512 {
            let at = i % 9;
            let words = std::array::from_fn::<_, 16, _>(|j| (16 * i + j) as u32);
            r.write(&words, at, || panic!());
            expected[at..at + 16].copy_from_slice(&words);
            assert_eq!(r.words().unwrap(), expected.as_slice());
            assert_eq!(r.words().unwrap().as_ptr(), ptr);
        }
        assert_eq!(old.words().unwrap()[23], 8);
        assert!(old.words().unwrap()[5..23].iter().all(|&x| x == 0));
        for mut root in [Root::None, Root::Table(7), Root::View(7, 9), old] {
            root.write(&[1], 0, || true);
            root.write(&[22; 5], 0, || panic!());
            assert_eq!(&root.words().unwrap()[..5], &[22; 5]);
            assert!(matches!(root, Root::Constants(_)));
        }
    }
    #[test]
    fn c32_constant_order_aliasing_and_rebinding() {
        for enabled in [false, true] {
            let mut r = Root::None;
            let mut legacy = None;
            let mut seed = 0x218b_36f1u32;
            let mut next = || {
                seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
                seed
            };
            for k in 0..65536 {
                if k % 11 == 0 {
                    r = match next() % 3 {
                        0 => Root::Table(42),
                        1 => Root::View(23, 24),
                        _ => Root::None,
                    };
                    legacy = None;
                }
                assert_eq!(r.words(), legacy.as_deref());
                let off = (next() % if k % 11 < 5 { 3 } else { 40 }) as usize;
                let count = next() % if k % 11 < 5 { 3 } else { 25 };
                let data = (0..count).map(|_| next()).collect::<Vec<_>>();
                let old = legacy.get_or_insert_with(Vec::new);
                let end = off + data.len();
                if old.len() < end {
                    old.resize(end, 0);
                }
                old[off..end].copy_from_slice(&data);
                r.write(&data, off, || enabled);
                let clone = r.clone();
                assert_eq!(clone.words(), Some(old.as_slice()));
                assert_eq!(
                    matches!(r, Root::Local(..) | Root::Quad(..)),
                    enabled && old.len() <= CAP
                );
            }
        }
    }
    #[test]
    fn c32_materialization_preserves_holes_and_overwrites() {
        let mut r = Root::View(1, 2);
        r.write(&[7], 3, || true);
        let reference = r.clone();
        r.write(&[12, 34, 56], 2, || panic!());
        assert_eq!(r.words(), Some(&[0, 0, 12, 34, 56][..]));
        assert_eq!(reference.words(), Some(&[0, 0, 0, 7][..]));
        r.write(&[], 9, || panic!());
        assert_eq!(r.words(), Some(&[0, 0, 12, 34, 56, 0, 0, 0, 0][..]));
    }
}
