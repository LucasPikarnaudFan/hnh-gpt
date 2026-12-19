//! RC2 experiment. Translate a newly scheduled external tail on the
//! requesting thread instead of racing a worker for the same recording.

use std::sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed};

static ON: AtomicBool = AtomicBool::new(false);
static COMPLETED: AtomicU64 = AtomicU64::new(0);

fn allowed(request: Option<&str>, auto: bool, diagnostics: bool, tracing: bool) -> bool {
    request == Some("1") && !auto && !diagnostics && !tracing
}

// Called once from start(), after AUTO is known and before creating workers.
pub(super) fn prime() {
    let request = std::env::var("HNH_GPT_1930_RC2_EXTERNAL").ok();
    if request.as_deref() != Some("1") {
        return;
    }
    let on = allowed(
        request.as_deref(),
        super::AUTO.get().copied().unwrap_or(true),
        cfg!(feature = "diagnostics"),
        super::trace_us() != 0,
    );
    ON.store(on, Relaxed);
    tracing::info!("hnh c30 external enabled={}", on);
}

#[inline]
pub(super) fn enabled() -> bool {
    ON.load(Relaxed)
}

#[inline]
pub(super) fn can_run(rewriting: bool, worker: bool) -> bool {
    !rewriting && !worker
}

#[inline]
pub(super) fn completed() {
    COMPLETED.fetch_add(1, Relaxed);
}

pub(super) fn report() {
    if !enabled() {
        return;
    }
    static FRAMES: AtomicU64 = AtomicU64::new(0);
    if FRAMES.fetch_add(1, Relaxed) % 120 == 119 {
        tracing::info!("hnh c30 external cumulative inline={}", COMPLETED.load(Relaxed));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use super::super::{Front, held};
    use std::sync::atomic::Ordering::Acquire;

    #[test]
    fn c30_external_explicit_fixed_mode_only() {
        for request in [None, Some("0"), Some("true"), Some("1 ")] {
            assert!(!allowed(request, false, false, false));
        }
        assert!(allowed(Some("1"), false, false, false));
        assert!(!allowed(Some("1"), true, false, false));
        assert!(!allowed(Some("1"), false, true, false));
        assert!(!allowed(Some("1"), false, false, true));
        assert!(can_run(false, false));
        assert!(!can_run(true, false));
        assert!(!can_run(false, true));
        assert!(!can_run(true, true));
    }

    #[test]
    fn c30_external_inline_finishes_target_once_without_closing() {
        let mut front = Front::default();
        front.begin(0, std::ptr::null());
        let recording = front.recording.clone().unwrap();
        front.hand_over_impl(true);
        front.hand_over_impl(true); // No new words.
        assert_eq!(recording.handed.load(Acquire), 1);
        assert_eq!(recording.translated.load(Acquire), 1);
        recording.wait(false);
        assert!(!recording.done());
        let inner = held(&recording.inner);
        assert!(!inner.scheduled && !inner.has_pending());
        assert_eq!(inner.finished, 1);
    }

    #[test]
    fn c30_external_does_not_take_over_existing_owner() {
        let mut front = Front::default();
        front.begin(0, std::ptr::null());
        let recording = front.recording.clone().unwrap();
        held(&recording.inner).scheduled = true;
        front.hand_over_impl(true);
        assert_eq!(recording.handed.load(Acquire), 1);
        assert_eq!(recording.translated.load(Acquire), 0);
        assert!(held(&recording.inner).has_pending());
        assert!(recording.run(true).is_none());
        recording.wait(false);
        assert_eq!(recording.translated.load(Acquire), 1);
        assert!(!held(&recording.inner).scheduled);
    }
}
