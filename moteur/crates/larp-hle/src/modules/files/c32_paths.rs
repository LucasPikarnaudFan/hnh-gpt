//! Cached, immutable prefix of the title package only. Lookups never
//! memoize a successful file open, file existence or a normalized tail.
//! A different mount of G permanently returns to the locked path.
use std::sync::{
    OnceLock,
    atomic::{AtomicBool, Ordering},
};
pub(super) struct Package {
    root: OnceLock<Box<[u16]>>,
    retired: AtomicBool,
}
impl Package {
    pub(super) const fn new() -> Self {
        Self {
            root: OnceLock::new(),
            retired: AtomicBool::new(false),
        }
    }
    // Called with the drive table locked, after the entry was replaced.
    pub(super) fn publish(&self, root: &[u16], enabled: bool) -> bool {
        if !enabled || root.is_empty() || self.retired.load(Ordering::Acquire) {
            self.retired.store(true, Ordering::Release);
            return false;
        }
        let installed = self.root.get_or_init(|| root.into());
        if installed.as_ref() != root {
            self.retired.store(true, Ordering::Release);
            return false;
        }
        true
    }
    #[inline]
    pub(super) fn resolve(&self, letter: u16, prefix: &[u16], tail: &[u16]) -> Option<Vec<u16>> {
        if letter != u16::from(b'G') || !prefix.is_empty() {
            return None;
        }
        let root = self.root.get()?;
        if self.retired.load(Ordering::Acquire)
            || root.len().saturating_add(tail.len()) >= super::LONG
        {
            return None;
        }
        let separator = !tail.first().is_some_and(|c| super::SEPARATORS.contains(c));
        let mut out = Vec::with_capacity(root.len() + usize::from(separator) + tail.len() + 1);
        out.extend_from_slice(root);
        if separator {
            out.push(u16::from(b'\\'));
        }
        out.extend_from_slice(tail);
        out.push(0);
        Some(out)
    }
}
pub(super) static TITLE: Package = Package::new();

#[cfg(test)]
mod tests {
    use super::*;
    fn wide(s: &str) -> Vec<u16> {
        s.encode_utf16().collect()
    }
    #[test]
    fn c32_package_conservative_routes() {
        let p = Package::new();
        let g = b'G' as u16;
        let r = wide("F:\\Jeu été");
        assert!(p.resolve(g, &[], &[]).is_none());
        assert!(p.publish(&r, true));
        assert!(p.publish(&r, true));
        assert!(p.resolve(b'T' as u16, &[], &[]).is_none());
        assert!(p.resolve(g, &[1], &[]).is_none());
        let exact = super::super::LONG - r.len();
        assert!(p.resolve(g, &[], &vec![42; exact - 1]).is_some());
        assert!(p.resolve(g, &[], &vec![42; exact]).is_none());
        assert!(!p.publish(&wide("D:\\Autre"), true));
        assert!(p.resolve(g, &[], &[]).is_none());
        assert!(!p.publish(&r, true));
        let off = Package::new();
        assert!(!off.publish(&r, false));
        assert!(off.resolve(g, &[], &[]).is_none());
    }
    #[test]
    fn c32_package_matches_original_utf16_join() {
        for root in [
            "D:\\",
            "D:\\Test",
            "\\\\serveur\\chemin",
            "F:\\Jeux\\Été 🚗",
        ] {
            let p = Package::new();
            let root = wide(root);
            assert!(p.publish(&root, true));
            for head in ["", "\\", "/", "//", "\\..\\", ".\\", "🔧/", "a/b"] {
                for n in 0..=260 {
                    let mut tail = wide(head);
                    tail.extend((0..n).map(|i| if i % 17 == 0 { 0xd801 } else { 0x41 }));
                    let got = p.resolve(71, &[], &tail);
                    if root.len() + tail.len() >= super::super::LONG {
                        assert!(got.is_none());
                    } else {
                        let mut reference = root.clone();
                        if !tail
                            .first()
                            .is_some_and(|c| super::super::SEPARATORS.contains(c))
                        {
                            reference.push(92)
                        }
                        reference.extend_from_slice(&tail);
                        reference.push(0);
                        assert_eq!(got.unwrap(), reference);
                    }
                }
            }
        }
    }
    #[test]
    fn c32_package_remount_retires_all_readers() {
        let p = Package::new();
        p.publish(&wide("D:\\game"), true);
        let barrier = std::sync::Barrier::new(9);
        std::thread::scope(|s| {
            for _ in 0..8 {
                let b = &barrier;
                let package = &p;
                s.spawn(move || {
                    assert!(package.resolve(71, &[], &[92, 65]).is_some());
                    b.wait();
                    b.wait();
                    assert!(package.resolve(71, &[], &[92, 65]).is_none());
                });
            }
            barrier.wait();
            assert!(!p.publish(&wide("D:\\other"), true));
            barrier.wait();
        });
    }
}
