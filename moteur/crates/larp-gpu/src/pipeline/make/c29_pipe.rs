//! Deduplicate only an acknowledged, permanent demand. The byte is local
//! to one Pending. Never deduplicate by shader, key, device or frame number.
use std::sync::{
    Mutex,
    atomic::{AtomicBool, Ordering},
};

#[inline]
pub(super) fn registration<Q>(
    queue: &Mutex<Q>,
    confirmed: Option<&AtomicBool>,
    visit: impl FnOnce(&mut Q) -> bool,
) -> bool {
    if confirmed.is_some_and(|flag| flag.load(Ordering::Acquire)) {
        return false;
    }
    let mut held = queue.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(flag) = confirmed {
        // A competing draw may have completed promotion and notifications
        // between the first load and our lock acquisition.
        if flag.load(Ordering::Relaxed) {
            return false;
        }
        if visit(&mut held) {
            flag.store(true, Ordering::Release);
        }
    } else {
        visit(&mut held);
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn c29_pipe_race_has_one_acknowledgement() {
        let q = Mutex::new(0);
        let flag = AtomicBool::new(false);
        std::thread::scope(|scope| {
            for _ in 0..6 {
                scope.spawn(|| {
                    for _ in 0..128 {
                        registration(&q, Some(&flag), |calls| {
                            *calls += 1;
                            true
                        });
                    }
                });
            }
        });
        assert_eq!(*q.lock().unwrap(), 1);
    }
    #[test]
    fn c29_pipe_reject_then_publish_after_visit() {
        let q = Mutex::new(0);
        let flag = AtomicBool::new(false);
        assert!(registration(&q, Some(&flag), |_| false));
        assert!(!flag.load(Ordering::Acquire));
        assert!(registration(&q, Some(&flag), |_| {
            assert!(!flag.load(Ordering::Acquire));
            true
        }));
        assert!(!registration(&q, Some(&flag), |_| panic!(
            "already registered"
        )));
        assert!(registration(&q, None, |_| true));
    }
}
