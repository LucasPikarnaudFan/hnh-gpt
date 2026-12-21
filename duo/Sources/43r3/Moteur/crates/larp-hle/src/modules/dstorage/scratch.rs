//! Reuse initialized file and inflate buffers (adapted from eyyun's
//! larpcity/larp #1544). Archive reads and decoded store hits use the same
//! slot. Both slots together retain at most the old store reader's allowance.

use std::cell::RefCell;
use std::collections::TryReserveError;
use std::ops::{Deref, DerefMut};
use std::sync::OnceLock;

pub(super) const RETAIN_CAP: usize = 8 << 20;
static PC43_LIMIT: OnceLock<usize> = OnceLock::new();
pub(super) fn set_limit(mib:usize){
    let _=PC43_LIMIT.set(mib.clamp(2,8)<<20);
}
#[inline]
fn retention_limit()->usize{PC43_LIMIT.get().copied().unwrap_or(RETAIN_CAP)}

#[derive(Clone, Copy)]
enum Slot {
    Read,
    Intermediate,
}

// C31: only consult the environment on a genuine candidate for borrowing.
// An explicit unknown setting keeps the original routing.
fn c31_ram() -> bool {
    static ENABLED: OnceLock<bool> = OnceLock::new();
    *ENABLED.get_or_init(|| match std::env::var("LARP_HNH_C31_RAM") {
        Err(std::env::VarError::NotPresent) => true,
        Ok(raw) => matches!(raw.trim(), "1" | "on" | "true"),
        _ => false,
    })
}

// Per-worker, no shared counter on the hot path. The same allocation can
// serve thousands of reads. Never add those byte counts up as RAM saved.
#[derive(Clone, Copy, Default)]
struct Loans {
    reads: u64,
    served: u64,
    largest_growth: usize,
}

thread_local! {
    static IDLE: RefCell<[Vec<u8>; 2]> = const { RefCell::new([Vec::new(), Vec::new()]) };
    static LOANS: std::cell::Cell<Loans> = const {
        std::cell::Cell::new(Loans { reads: 0, served: 0, largest_growth: 0 })
    };
}

/// A request owns its bytes until its last use, including on decoder replay.
/// The vector keeps its initialized high-water mark. Only the current prefix
/// is visible, and file reads must fill it completely before it can be used.
pub(super) struct Scratch {
    bytes: Vec<u8>,
    len: usize,
    slot: Slot,
}

impl Scratch {
    pub(super) fn read(len: usize) -> Result<Self, TryReserveError> {
        Self::take(Slot::Read, len, false)
    }

    /// Full file reads that will not need another Scratch before release.
    /// Source bytes are still filled and checked by the original reader.
    pub(super) fn read_solo(len: usize) -> Result<Self, TryReserveError> {
        Self::take(Slot::Read, len, true)
    }

    pub(super) fn intermediate(len: usize) -> Result<Self, TryReserveError> {
        Self::take(Slot::Intermediate, len, false)
    }

    fn take(mut slot: Slot, len: usize, solo: bool) -> Result<Self, TryReserveError> {
        let retention=retention_limit();
        let mut growth = 0;
        let mut bytes = if (1..=retention).contains(&len) {
            IDLE.with_borrow_mut(|idle| {
                let index = slot as usize;
                if len + idle[1 - index].capacity() <= retention {
                    // RC2 would grow the read buffer. Borrow the already
                    // initialized donor instead, preserving both home slots.
                    // A live decoder has moved its vector out of IDLE.
                    if solo && matches!(slot, Slot::Read) && idle[index].capacity() < len
                        && idle[1 - index].len() >= len && c31_ram()
                    {
                        growth = len - idle[index].capacity();
                        slot = Slot::Intermediate;
                        return std::mem::take(&mut idle[1 - index]);
                    }
                    std::mem::take(&mut idle[index])
                } else if matches!(slot, Slot::Read) && idle[Slot::Intermediate as usize].len() >= len {
                    // A previous two-stage decode may occupy the entire allowance.
                    // Let ordinary reads reuse that idle allocation. A live decode
                    // always owns its bytes and cannot be displaced here.
                    std::mem::take(&mut idle[Slot::Intermediate as usize])
                } else {
                    Vec::new()
                }
            })
        } else {
            Vec::new()
        };
        if growth != 0 {
            LOANS.with(|cell| {
                let mut m = cell.get();
                m.reads += 1;
                m.served += len as u64;
                m.largest_growth = m.largest_growth.max(growth);
                cell.set(m);
                #[cfg(not(test))]
                if m.reads == 1 || m.reads % 8192 == 0 {
                    tracing::info!(
                        loans = m.reads, served_bytes = m.served,
                        largest_growth_bytes = m.largest_growth,
                        "hnh c31 ram worker cumulative"
                    );
                }
            });
        }
        if bytes.len() < len {
            bytes.try_reserve_exact(len - bytes.len())?;
            bytes.resize(len, 0);
        }
        Ok(Self { bytes, len, slot })
    }

    pub(super) fn truncate(&mut self, len: usize) {
        self.len = self.len.min(len);
    }
}

impl Deref for Scratch {
    type Target = [u8];

    fn deref(&self) -> &[u8] {
        &self.bytes[..self.len]
    }
}

impl DerefMut for Scratch {
    fn deref_mut(&mut self) -> &mut [u8] {
        &mut self.bytes[..self.len]
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let retention=retention_limit();
        let cap = self.bytes.capacity();
        if !(1..=retention).contains(&cap) {
            return;
        }
        let _ = IDLE.try_with(|cell| {
            let Ok(mut idle) = cell.try_borrow_mut() else {
                return;
            };
            let slot = self.slot as usize;
            if cap > idle[slot].capacity() && cap + idle[1 - slot].capacity() <= retention {
                idle[slot] = std::mem::take(&mut self.bytes);
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn held() -> usize {
        IDLE.with_borrow(|idle| idle.iter().map(Vec::capacity).sum())
    }

    #[test]
    fn c31_solo_stream_keeps_the_two_home_buffers_and_never_resizes_the_donor() {
        const SMALL: usize = 64 << 10;
        const DONOR: usize = 4 << 20;
        let mut read = Scratch::read(SMALL).unwrap();
        read.fill(0x10);
        let mut middle = Scratch::intermediate(DONOR).unwrap();
        middle.fill(0xb7);
        let donor = middle.as_ptr();
        let own = read.as_ptr();
        drop((read, middle));
        let start = held();
        let mut checksum = 0u64;
        for i in 1..=64usize {
            let len = (1 + (i - 1) % 4) << 20;
            let mut s = Scratch::read_solo(len).unwrap();
            if c31_ram() {
                assert_eq!(s.as_ptr(), donor);
            }
            assert_eq!(s.len(), len);
            // The caller must fill every requested byte before consuming it.
            s.fill(i as u8);
            checksum += u64::from(s[0]) + u64::from(s[len - 1]);
        }
        assert_eq!(checksum, 4160);
        let m = LOANS.with(std::cell::Cell::get);
        let end = held();
        assert_eq!(m.reads, if c31_ram() { 64 } else { 0 });
        assert_eq!(m.largest_growth, if c31_ram() { DONOR - SMALL } else { 0 });
        assert_eq!(end, if c31_ram() { start } else { 2 * DONOR });
        let small = Scratch::read(64).unwrap();
        let middle = Scratch::intermediate(DONOR).unwrap();
        assert_eq!(middle.as_ptr(), donor);
        if c31_ram() {
            assert_eq!(small.as_ptr(), own);
            assert_eq!(&*small, &[0x10; 64]);
        }
        println!(
            "c31_synthetic on={} reads=64 loans={} served_bytes={} start_bytes={start} end_bytes={end} checksum={checksum}",
            c31_ram(), m.reads, m.served
        );
    }

    #[test]
    fn c31_live_paired_small_and_outlier_requests_do_not_borrow() {
        let mut middle = Scratch::intermediate(16384).unwrap();
        middle.fill(0x88);
        let donor = middle.as_ptr();
        let mut read = Scratch::read_solo(2048).unwrap();
        read.fill(0x11);
        assert_eq!(&*middle, &[0x88; 16384]);
        let own = read.as_ptr();
        drop((middle, read));
        assert_eq!(Scratch::read_solo(1024).unwrap().as_ptr(), own);
        assert!(Scratch::read_solo(0).unwrap().is_empty());
        assert_ne!(Scratch::read(4096).unwrap().as_ptr(), donor);
        assert_ne!(Scratch::read_solo(32768).unwrap().as_ptr(), donor);
        assert_ne!(Scratch::read_solo(RETAIN_CAP + 1).unwrap().as_ptr(), donor);
        assert_eq!(Scratch::intermediate(16384).unwrap().as_ptr(), donor);
        assert_eq!(LOANS.with(std::cell::Cell::get).reads, 0);
        assert!(held() <= RETAIN_CAP);
    }

    #[test]
    fn c31_failed_partial_read_returns_the_donor_without_publishing_a_tail() {
        drop(Scratch::intermediate(8192).unwrap());
        let mut partial = Scratch::read_solo(4096).unwrap();
        partial[..4].fill(0x99);
        drop(partial);
        let mut next = Scratch::read_solo(128).unwrap();
        next.fill(0x77);
        next.truncate(3);
        assert_eq!(&*next, &[0x77; 3]);
        drop(next);
        assert_eq!(LOANS.with(std::cell::Cell::get).reads, if c31_ram() { 2 } else { 0 });
    }

    #[test]
    fn simultaneous_stages_expose_only_their_prefix_and_reuse_initialized_bytes() {
        let mut source = Scratch::read(8192).unwrap();
        source.fill(0x2a);
        let mut packed = Scratch::intermediate(16384).unwrap();
        packed.fill(0x7a);
        packed.truncate(12);
        assert_eq!(&*packed, &[0x7a; 12]);
        assert_eq!(&*source, &[0x2a; 8192]);
        let addresses = (source.as_ptr(), packed.as_ptr());
        drop((source, packed));
        let source = Scratch::read(4).unwrap();
        let packed = Scratch::intermediate(512).unwrap();
        assert_eq!((source.as_ptr(), packed.as_ptr()), addresses);
        assert_eq!(&*source, &[0x2a; 4]);
        assert_eq!(&*packed, &[0x7a; 512]);
    }

    #[test]
    fn a_large_idle_intermediate_becomes_the_read_buffer() {
        let packed = Scratch::intermediate(RETAIN_CAP).unwrap();
        let at = packed.as_ptr();
        drop(packed);
        for _ in 0..3 {
            let source = Scratch::read(1 << 20).unwrap();
            assert_eq!(source.as_ptr(), at);
            assert_eq!(source.len(), 1 << 20);
        }
        IDLE.with_borrow(|idle| assert_eq!(idle.iter().map(Vec::capacity).sum::<usize>(), RETAIN_CAP));
    }

    #[test]
    fn two_stages_share_one_retention_limit_and_outliers_leave_warm_storage_intact() {
        let source = Scratch::read(RETAIN_CAP / 2).unwrap();
        let at = source.as_ptr();
        drop(source);
        drop(Scratch::intermediate(RETAIN_CAP / 2).unwrap());
        drop(Scratch::read(RETAIN_CAP / 2 + 1).unwrap());
        drop(Scratch::intermediate(RETAIN_CAP / 2 + 1).unwrap());
        drop(Scratch::read(RETAIN_CAP + 1).unwrap());
        IDLE.with_borrow(|idle| {
            assert!(idle.iter().map(Vec::capacity).sum::<usize>() <= RETAIN_CAP)
        });
        assert_eq!(Scratch::read(1).unwrap().as_ptr(), at);
    }
}
