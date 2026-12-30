//! Un seul producteur. Une tentative de chauffe ratée laisse la voie normale disponible.
use std::sync::{Mutex, OnceLock};

pub(super) struct Pret<T> {
    publie: OnceLock<Option<T>>,
    fabrique: Mutex<()>,
}

impl<T> Pret<T> {
    pub(super) const fn neuf() -> Self {
        Self {
            publie: OnceLock::new(),
            fabrique: Mutex::new(()),
        }
    }

    pub(super) fn obtenir(&self, chauffe: bool, creer: impl FnOnce() -> Option<T>) -> Option<&T> {
        if let Some(v) = self.publie.get() {
            return v.as_ref();
        }
        let _garde = self.fabrique.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(v) = self.publie.get() {
            return v.as_ref();
        }
        let v = creer();
        if v.is_some() || !chauffe {
            let _ = self.publie.set(v);
        }
        self.publie.get().and_then(Option::as_ref)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn echec_de_chauffe_puis_reprise() {
        let p = Pret::neuf();
        assert_eq!(p.obtenir(true, || None), None);
        assert_eq!(p.obtenir(false, || Some(3)), Some(&3));
        assert_eq!(p.obtenir(false, || panic!()), Some(&3));
    }
    #[test]
    fn ne_pas_reessayer_a_chaque_image() {
        let p = Pret::<u8>::neuf();
        assert!(p.obtenir(false, || None).is_none());
        assert!(p.obtenir(false, || panic!()).is_none());
    }
    #[test]
    fn simultane() {
        use std::sync::atomic::{AtomicUsize, Ordering};
        let p = Pret::neuf();
        let n = AtomicUsize::new(0);
        std::thread::scope(|s| {
            for chauffe in [true, false, false, true] {
                let (p, n) = (&p, &n);
                s.spawn(move || {
                    assert_eq!(
                        p.obtenir(chauffe, || Some(n.fetch_add(1, Ordering::Relaxed))),
                        Some(&0)
                    );
                });
            }
        });
        assert_eq!(n.into_inner(), 1);
    }
}
