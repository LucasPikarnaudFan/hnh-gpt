//! C21 A5. File-backed raw reads into the layer's own temporary mip buffer.
//! No new pointer access. The caller still owns the file reference, the mip
//! hold and the staging ticket until the existing completion path runs.
//! Disabled unless selected for the lifetime of the private process.
use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed};
use std::time::Instant;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Mode {
    Off,
    Observe,
    Direct,
    Compare,
}
impl Mode {
    fn parse(name: Option<&str>) -> Self {
        match name {
            Some("mesure") => Self::Observe,
            Some("direct") => Self::Direct,
            Some("direct+mesure") => Self::Compare,
            _ => Self::Off,
        }
    }
    fn direct(self) -> bool {
        matches!(self, Self::Direct | Self::Compare)
    }
    pub(super) fn measure(self) -> bool {
        matches!(self, Self::Observe | Self::Compare)
    }
}

pub(super) fn mode() -> Mode {
    static MODE: OnceLock<Mode> = OnceLock::new();
    *MODE.get_or_init(|| Mode::parse(std::env::var("LARP_HNH_C21_MIP_READ").ok().as_deref()))
}

static DISABLED: AtomicBool = AtomicBool::new(false);

// The call site passes the exact options word. Only zero means a plain,
// uncompressed file source. A held HNH buffer, never a title address.
// The cap keeps first tests within the normal staging ceiling. Admission
// and queue order do not change even when no scratch is actually needed.
fn eligible(raw: bool, mip: bool, n: usize, capacity: usize) -> bool {
    raw && mip && n != 0 && n <= capacity && n <= 32 * 1024 * 1024
}
pub(super) fn use_direct(raw: bool, mip: bool, n: usize, capacity: usize) -> bool {
    eligible(raw, mip, n, capacity) && mode().direct() && !DISABLED.load(Relaxed)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Outcome<E> {
    Done,
    End(E),
    Retry,
}
fn attempt<E: Copy + PartialEq>(
    out: &mut [u8],
    end: E,
    disabled: &AtomicBool,
    read: impl FnOnce(&mut [u8]) -> Result<(), E>,
) -> Outcome<E> {
    match read(out) {
        Ok(()) => Outcome::Done,
        Err(e) => {
            // A partial read is not a successful load. A failed mip cannot
            // be published by landed(). Also clear any prefix before retry.
            out.fill(0);
            if e == end {
                Outcome::End(e)
            } else {
                disabled.store(true, Relaxed);
                Outcome::Retry
            }
        }
    }
}

// Invoked inside the existing into_destination, once per eligible request.
// Err(e) takes the normal completion/error path. An unexpected I/O error
// disables new direct reads for this run, then asks for the original read
// once. No successful request can be partially written or published twice.
pub(super) fn fill<E: Copy + PartialEq>(
    out: &mut [u8],
    end: E,
    direct: impl FnOnce(&mut [u8]) -> Result<(), E>,
    fallback: impl FnOnce(&mut [u8]) -> Result<(), E>,
) -> Result<usize, E> {
    match attempt(out, end, &DISABLED, direct) {
        Outcome::Done => {
            if mode().measure() {
                DIRECT.fetch_add(1, Relaxed);
                AVOIDED.fetch_add(out.len() as u64, Relaxed);
            }
        }
        Outcome::End(e) => return Err(e),
        Outcome::Retry => {
            RETRIED.fetch_add(1, Relaxed);
            fallback(out)?;
        }
    }
    Ok(out.len())
}

static REQUESTS: AtomicU64 = AtomicU64::new(0);
static DIRECT: AtomicU64 = AtomicU64::new(0);
static RETRIED: AtomicU64 = AtomicU64::new(0);
static AVOIDED: AtomicU64 = AtomicU64::new(0);
static FAILED: AtomicU64 = AtomicU64::new(0);
static ELIGIBLE: AtomicU64 = AtomicU64::new(0);
static RAW_MIP_BYTES: AtomicU64 = AtomicU64::new(0);
static ZLIB_MIP_BYTES: AtomicU64 = AtomicU64::new(0);
static BC_MIP_BYTES: AtomicU64 = AtomicU64::new(0);
static COMBINED_MIP_BYTES: AtomicU64 = AtomicU64::new(0);
static START: OnceLock<Instant> = OnceLock::new();
static MAX_US: AtomicU64 = AtomicU64::new(0);
static AGE: [AtomicU64; 32] = [const { AtomicU64::new(0) }; 32];

fn tick() -> u64 {
    START
        .get_or_init(Instant::now)
        .elapsed()
        .as_micros()
        .min(u128::from(u64::MAX - 1)) as u64
        + 1
}
pub(super) fn stamp() -> u64 {
    if mode().measure() { tick() } else { 0 }
}
fn bin(us: u64) -> usize {
    (64 - us.leading_zeros() as usize).min(31)
}
fn upper_p95(hist: &[u64; 32]) -> Option<u64> {
    let total: u64 = hist.iter().sum();
    if total == 0 {
        return None;
    }
    let mut rank = total - total / 20;
    for (i, n) in hist.iter().enumerate() {
        if rank <= *n {
            return (i < 31).then(|| (1u64 << i) - 1);
        }
        rank -= n;
    }
    None
}
pub(super) fn taken(queued: u64) {
    if queued == 0 {
        return;
    }
    let us = tick().saturating_sub(queued);
    MAX_US.fetch_max(us, Relaxed);
    AGE[bin(us)].fetch_add(1, Relaxed);
}
#[derive(Debug)]
pub(super) struct Snapshot {
    pub(super) completed: u64,
    pub(super) failed: u64,
    pub(super) eligible: u64,
    pub(super) direct: u64,
    pub(super) retry: u64,
    pub(super) avoided_bytes: u64,
    pub(super) mip_dest_bytes: [u64; 4],
    pub(super) starts: u64,
    pub(super) queue_max_us: u64,
    pub(super) queue_p95_hi_us: Option<u64>,
}
pub(super) fn complete(
    mip: bool,
    raw: bool,
    zlib: bool,
    bc: bool,
    n: usize,
    dest: usize,
    ok: bool,
) -> Option<Snapshot> {
    if !mode().measure() {
        return None;
    }
    if !ok {
        FAILED.fetch_add(1, Relaxed);
    }
    if eligible(raw, mip, n, dest) {
        ELIGIBLE.fetch_add(1, Relaxed);
    }
    if mip {
        let c = match (zlib, bc) {
            (false, false) => &RAW_MIP_BYTES,
            (true, false) => &ZLIB_MIP_BYTES,
            (false, true) => &BC_MIP_BYTES,
            (true, true) => &COMBINED_MIP_BYTES,
        };
        c.fetch_add(dest as u64, Relaxed);
    }
    let count = REQUESTS.fetch_add(1, Relaxed) + 1;
    if count != 1 && !count.is_multiple_of(16384) {
        return None;
    }
    let hist = std::array::from_fn(|i| AGE[i].load(Relaxed));
    Some(Snapshot {
        completed: count,
        failed: FAILED.load(Relaxed),
        eligible: ELIGIBLE.load(Relaxed),
        direct: DIRECT.load(Relaxed),
        retry: RETRIED.load(Relaxed),
        avoided_bytes: AVOIDED.load(Relaxed),
        mip_dest_bytes: [
            RAW_MIP_BYTES.load(Relaxed),
            ZLIB_MIP_BYTES.load(Relaxed),
            BC_MIP_BYTES.load(Relaxed),
            COMBINED_MIP_BYTES.load(Relaxed),
        ],
        starts: hist.iter().sum(),
        queue_max_us: MAX_US.load(Relaxed),
        queue_p95_hi_us: upper_p95(&hist),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn c21_raw_mip_only() {
        for n in [0, 1, 7, 4096, 1 << 20, 32 << 20, (32 << 20) + 1, usize::MAX] {
            assert!(!eligible(false, true, n, usize::MAX));
            assert!(!eligible(true, false, n, usize::MAX));
            assert_eq!(eligible(true, true, n, n), (1..=32 << 20).contains(&n));
            assert!(!eligible(true, true, n, n.saturating_sub(1)));
        }
        for val in [None, Some("0"), Some("1"), Some("DIRECT"), Some("mesure")] {
            assert!(!Mode::parse(val).direct());
        }
        assert!(!Mode::parse(Some("direct")).measure());
        assert!(Mode::parse(Some("direct+mesure")).measure());
        assert!(Mode::parse(Some("direct+mesure")).direct());
    }
    #[test]
    fn c21_partial_and_retry() {
        let blocked = AtomicBool::new(false);
        let mut out = [0x55; 37];
        assert_eq!(
            attempt(&mut out, 1, &blocked, |buf| {
                buf[..3].fill(7);
                Err(1)
            }),
            Outcome::End(1)
        );
        assert_eq!(out, [0; 37]);
        assert!(!blocked.load(Relaxed));
        assert_eq!(
            attempt(&mut out, 1, &blocked, |buf| {
                buf[..13].fill(1);
                Err(2)
            }),
            Outcome::Retry
        );
        assert!(blocked.load(Relaxed));
        assert_eq!(out, [0; 37]);
    }
    #[test]
    fn c21_exact_prefix() {
        let mut out = [0x55; 127];
        assert_eq!(
            fill(
                &mut out[..111],
                7,
                |b| {
                    b.fill(8);
                    Ok(())
                },
                |_| panic!("retry after success")
            ),
            Ok(111)
        );
        assert_eq!(out[..111], [8; 111]);
        assert_eq!(out[111..], [0x55; 16]);
    }
    #[test]
    fn c21_queue_bound() {
        let mut hist = [0u64; 32];
        assert_eq!(upper_p95(&hist), None);
        hist[bin(0)] = 19;
        hist[bin(128)] = 1;
        assert_eq!(upper_p95(&hist), Some(0));
        hist[bin(130)] += 1;
        assert_eq!(upper_p95(&hist), Some(255));
        assert_eq!(bin(u64::MAX), 31);
    }
}
