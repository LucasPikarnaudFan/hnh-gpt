//! Same ordered descriptors and epoch; only their temporary storage changes.
//! The pointed-to bytes are still copied after dropping the feed lock.
use smallvec::SmallVec;
use std::sync::OnceLock;

type Part = (usize, *mut u8, usize);

pub(super) enum Batch {
    Heap(Vec<Part>),
    Local(SmallVec<[Part; 4]>),
}

impl Batch {
    #[inline]
    pub(super) fn for_thread() -> Self {
        static LOCAL: OnceLock<bool> = OnceLock::new();
        let local = *LOCAL.get_or_init(|| {
            let on = std::env::var("LARP_HNH_C25_UPLOADS").as_deref() == Ok("1");
            #[cfg(not(test))]
            tracing::info!("hnh c25 upload batch={}", if on { "local" } else { "heap" });
            on
        });
        Self::new(local)
    }
    #[inline]
    fn new(local: bool) -> Self {
        if local {
            Self::Local(SmallVec::new())
        } else {
            Self::Heap(Vec::new())
        }
    }
    #[inline]
    pub(super) fn push(&mut self, item: Part) {
        match self {
            Self::Heap(v) => v.push(item),
            Self::Local(v) => v.push(item),
        }
    }
    #[inline]
    pub(super) fn clear(&mut self) {
        match self {
            Self::Heap(v) => v.clear(),
            Self::Local(v) => v.clear(),
        }
    }
}

impl std::ops::Deref for Batch {
    type Target = [Part];
    #[inline]
    fn deref(&self) -> &[Part] {
        match self {
            Self::Heap(v) => v.as_slice(),
            Self::Local(v) => v.as_slice(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn c25_batch_order_lengths_retry() {
        let mut bytes = [0u8; 32];
        let mut a = Batch::new(false);
        let mut b = Batch::new(true);
        let mut counter = 0;
        for n in [0, 1, 2, 4, 0, 3, 5, 1, 7, 128, 4096, 0, 2] {
            for i in 0..n {
                let piece = (i % 11, std::ptr::from_mut(&mut bytes[i % 32]), (i % 8) + 1);
                a.push(piece);
                b.push(piece);
            }
            assert_eq!(a.len(), n);
            assert_eq!(&*a, &*b);
            counter += n;
            if counter <= 10 {
                assert!(matches!(&b,Batch::Local(v) if !v.spilled()));
            }
            if n > 4 {
                assert!(matches!(&b,Batch::Local(v) if v.spilled()));
            }
            a.clear();
            b.clear();
            assert!(a.is_empty() && b.is_empty());
        }
    }
    #[test]
    fn c25_batch_real_switch() {
        assert_eq!(
            matches!(Batch::for_thread(), Batch::Local(_)),
            std::env::var("LARP_HNH_C25_UPLOADS").as_deref() == Ok("1")
        );
    }
    #[test]
    fn c25_batch_stack_and_spill() {
        for n in 0..=17 {
            let mut a = Batch::new(true);
            for k in 0..n {
                a.push((k, std::ptr::null_mut(), k + 1));
            }
            assert!(matches!(a,Batch::Local(ref v) if v.spilled()==(n>4)));
        }
    }
}
