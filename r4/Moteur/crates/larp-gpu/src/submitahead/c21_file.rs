//! HNH C21 A4. Passive FIFO completion stamps and optional direct ticket wait.
//! Parent queue remains the only source of truth. No new or reordered work,
//! no spin, no allocations or logging under the queue lock.
//! Mode is immutable for the process. The default retains the old path.
use std::sync::{
    OnceLock,
    atomic::{AtomicU64, Ordering::SeqCst},
};
use std::time::Instant;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Mode {
    Original,
    Measure,
    Direct,
    DirectMeasured,
}
fn parse(raw: Option<&str>) -> Mode {
    match raw {
        Some("mesure") => Mode::Measure,
        Some("signal") => Mode::Direct,
        Some("signal+mesure") => Mode::DirectMeasured,
        _ => Mode::Original,
    }
}
impl Mode {
    fn direct(self) -> bool {
        matches!(self, Self::Direct | Self::DirectMeasured)
    }
    fn measure(self) -> bool {
        matches!(self, Self::Measure | Self::DirectMeasured)
    }
}
#[inline]
fn mode() -> Mode {
    static MODE: OnceLock<Mode> = OnceLock::new();
    *MODE.get_or_init(|| {
        if super::fifo193() {
            parse(std::env::var("LARP_HNH_C21_FILE").ok().as_deref())
        } else {
            Mode::Original
        }
    })
}

// Single writer. Stamp just before the release of ticket T. If T+128 has
// started overwriting its slot then DONE is already >= T+127. The second
// sequentially consistent load rejects even a partially published wrap.
const N: usize = 128;
static END_NS: [AtomicU64; N] = [const { AtomicU64::new(0) }; N];
fn stamp(t: Instant) -> u64 {
    static START: OnceLock<Instant> = OnceLock::new();
    t.saturating_duration_since(*START.get_or_init(|| t))
        .as_nanos() as u64
}
#[inline]
pub(super) fn completing(ticket: u64) {
    if mode().measure() {
        END_NS[ticket as usize % N].store(stamp(Instant::now()), SeqCst);
    }
}
fn valid(t: u64, done: u64) -> bool {
    done >= t && done - t < (N - 1) as u64
}

#[inline]
pub(super) fn direct_channel() -> bool { mode().direct() }

#[inline]
pub(super) fn notify() {
    if mode().direct() {
        crate::fence::wake_address(super::DONE.as_ptr().cast());
    }
}

type Locked = std::sync::MutexGuard<'static, super::Line>;

/// LINE guards registration and the monotone predicate. All candidate waiters
/// still register their target under LINE. Only one blocking wait is attempted.
/// A return before our own ticket (including a spurious wake, timeout or API
/// failure) falls back to the original predicate loop with the same target.
/// An early completion before entering WaitOnAddress changes the comparison
/// value. DONE is written only after run(work) has returned.
pub(super) fn finish(mut line: Locked, target: u64, why: u8, since: Option<Instant>) {
    if line.done >= target {
        return;
    }
    let policy = mode();
    let measure = policy.measure();
    let started = measure.then(Instant::now);
    let at_entry = line.done;
    let c23_start = crate::c23_chain::now();
    let mut shortcut = false;
    let mut waits = 0_u64;
    let fallback = if policy.direct() {
        let expected = line.done;
        line.wake.register(target);
        if super::wake27::mode().track() { line.channels.address = true; }
        drop(line);
        waits += 1;
        // SAFETY: DONE is a static, aligned AtomicU64. expected is an aligned
        // live local u64 for this synchronous call, same width as DONE.
        unsafe {
            crate::fence::wait_on_address(
                super::DONE.as_ptr().cast(),
                std::ptr::from_ref(&expected).cast(),
                std::mem::size_of::<u64>(),
                4,
            );
        }
        if super::DONE.load(SeqCst) >= target {
            shortcut = true;
            None
        } else {
            Some(super::lock())
        }
    } else {
        Some(line)
    };
    if let Some(mut pending) = fallback {
        while pending.done < target {
            if super::fifo193() {
                pending.wake.register(target);
            }
            waits += 1;
            if super::wake27::mode().track() { pending.channels.ran = true; }
            pending = super::RAN.wait(pending).unwrap_or_else(|e| e.into_inner());
        }
    }
    crate::c23_chain::drain(why, at_entry + 1, target, c23_start, waits);
    if let Some(entered) = started {
        let resumed = Instant::now();
        let ns = stamp(resumed);
        let last = END_NS[target as usize % N].load(SeqCst);
        let valid = valid(target, super::DONE.load(SeqCst)) && last <= ns;
        let elapsed_ns = resumed.saturating_duration_since(entered).as_nanos() as u64;
        let tail_ns = if valid { ns - last } else { 0 };
        let lock_ns = since.map(|t| entered.saturating_duration_since(t).as_nanos() as u64);
        // Includes producer bookkeeping, notification and any scheduler delay.
        // Never classify this residual as CPU-ready or lost time.
        tracing::info!(
            "hnh c21 fifo mode={policy:?} presented_observed={} reason={why} ticket={target} done_at_entry={at_entry} wait_calls={waits} direct={shortcut} enter_ns={lock_ns:?} wait_ns={elapsed_ns} tail_valid={valid} tail_ns={tail_ns}",
            crate::queue::presented()
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn default_is_off() {
        for v in [None, Some(""), Some("1"), Some("SIGNAL"), Some("signal ")] {
            assert_eq!(parse(v), Mode::Original);
        }
        assert!(!parse(Some("mesure")).direct());
        assert!(!parse(Some("signal")).measure());
        assert!(parse(Some("signal+mesure")).measure());
        assert!(parse(Some("signal+mesure")).direct());
    }
    #[test]
    fn reject_incomplete_or_reused_slot() {
        for t in 1..512 {
            assert!(!valid(t, t - 1));
            assert!(valid(t, t));
            assert!(valid(t, t + 126));
            assert!(!valid(t, t + 127));
            assert!(!valid(t, t + 128));
        }
    }
}
// Called before the worker starts, outside the queue lock.
#[inline]
pub(super) fn prime() {
    let _ = mode();
}
