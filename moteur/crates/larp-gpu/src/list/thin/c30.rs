//! C30. Translate adjacent, list-local root edits under one state lock.
//! No list calls are removed or reordered. A second opt-in enables the C27
//! sealed-batch rescan guard for the complete C29 flow profile.

use super::{Plain, ROOT_VIEW, SHARD, SHARDS, TABLE, next_command};
use std::sync::{
    OnceLock,
    atomic::{AtomicU64, Ordering::Relaxed},
};

fn cpu_allowed(request: Option<&str>, diagnostics: bool) -> bool {
    request == Some("1") && !diagnostics
}

fn resume_allowed(
    request: Option<&str>,
    cpu: Option<&str>,
    old_flag: bool,
    active: impl FnMut(&str) -> bool,
) -> bool {
    request == Some("1")
        && cpu == Some("cpu")
        && !old_flag
        && ["UPLOAD", "RETURN", "STORAGE", "DISPATCH"]
            .into_iter()
            .all(active)
}

#[inline]
pub(super) fn enabled() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| {
        let request = std::env::var("HNH_GPT_1930_CPU").ok();
        // Keep per-call diagnostics, including writers::view and copystat.
        let on = cpu_allowed(request.as_deref(), cfg!(feature = "diagnostics"));
        if request.as_deref() == Some("1") {
            tracing::info!("hnh c30 root batches enabled={}", on);
        }
        on
    })
}

#[inline]
pub(super) fn reprise() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| {
        let request = std::env::var("HNH_GPT_1930_REPRISE").ok();
        if request.as_deref() != Some("1") {
            return false;
        }
        // The shared C29 selector also rejects conflicting flags and partial
        // CPU masks. Do not set C27_THIN_DRAIN, which would disable FLOW.
        let ok = resume_allowed(
            request.as_deref(),
            std::env::var("LARP_HNH_C26_SUBMIT").ok().as_deref(),
            super::c27_no_rescan(),
            larp_core::c29_flow::active,
        );
        tracing::info!("hnh c30 reprise enabled={} requires=cpu+flow", ok);
        ok
    })
}

pub(super) fn prime() {
    let _ = enabled();
    let _ = reprise();
}

// Translators report once per non-empty chunk, outside the list's lock.
// Additional inline translators share the last cell, never a queue.
#[repr(align(64))]
struct Cell(AtomicU64);
static SAVED: [Cell; SHARDS] = [const { Cell(AtomicU64::new(0)) }; SHARDS];
static RESCANS: AtomicU64 = AtomicU64::new(0);

#[inline]
pub(super) fn saved(count: u64) {
    SAVED[SHARD.get()].0.fetch_add(count, Relaxed);
}

#[inline]
pub(super) fn skipped(count: usize) {
    RESCANS.fetch_add(count as u64, Relaxed);
}

pub(super) fn report() {
    if !enabled() && !reprise() {
        return;
    }
    static FRAMES: AtomicU64 = AtomicU64::new(0);
    if FRAMES.fetch_add(1, Relaxed) % 120 != 0 {
        return;
    }
    let locks = SAVED.iter().map(|s| s.0.load(Relaxed)).sum::<u64>();
    tracing::info!(
        "hnh c30 cpu cumulative locks_avoided={} rescans_avoided={}",
        locks,
        RESCANS.load(Relaxed),
    );
}

// Only decoded root setters. In particular, never route a draw, a pipeline
// change, a fence, a reset, an upload, or a call carrying raw pointers here.
#[derive(Copy, Clone, Debug, Eq, PartialEq)]
pub(super) enum Edit {
    View(bool, u32, u64, u64),
    Table(bool, u32, u64, Option<u64>),
    Constant(bool, u32, u32, u32),
}

impl Edit {
    #[inline]
    pub(super) fn decode(op: u64, words: &[u64]) -> Option<Self> {
        const CV: u64 = Plain::COMPUTE_VIEW as u64;
        const GV: u64 = Plain::GRAPHICS_VIEW as u64;
        const CC: u64 = Plain::COMPUTE_CONSTANT as u64;
        const GC: u64 = Plain::GRAPHICS_CONSTANT as u64;
        match (op, words) {
            (ROOT_VIEW, &[flags, address, size]) => Some(Self::View(
                flags & 1 != 0,
                (flags >> 32) as u32,
                address,
                size,
            )),
            (TABLE, &[flags, handle, layout]) => Some(Self::Table(
                flags & 1 != 0,
                (flags >> 32) as u32,
                handle,
                (flags & 2 != 0).then_some(layout),
            )),
            (CV | GV, &[slot, address]) => Some(Self::View(op == CV, slot as u32, address, 0)),
            (CC | GC, &[slot, value, offset]) => Some(Self::Constant(
                op == CC,
                slot as u32,
                value as u32,
                offset as u32,
            )),
            _ => None,
        }
    }

    #[inline]
    pub(super) fn apply(self, state: &mut crate::draw::State) {
        match self {
            Self::View(compute, slot, address, size) => {
                state.set_view(compute, slot, address, size)
            }
            Self::Table(compute, slot, handle, layout) => {
                state.set_table_noted(compute, slot, handle, layout)
            }
            Self::Constant(compute, slot, value, offset) => {
                state.set_constants(compute, slot, &[value], offset)
            }
        }
    }
}

pub(super) struct Pair<'a> {
    first: Edit,
    second: Edit,
    tail: &'a [u64],
    ordinal: u64,
}

// Look ahead only in the current chunk. The caller must poll abandonment
// *before* command 64, 128, ... so never consume that command speculatively.
#[inline]
pub(super) fn pair<'a>(
    op: u64,
    words: &[u64],
    mut rest: &'a [u64],
    ordinal: u64,
) -> Option<Pair<'a>> {
    if ordinal % 64 == 63 {
        return None;
    }
    let first = Edit::decode(op, words)?;
    let (next, args) = next_command(&mut rest)?;
    let second = Edit::decode(next, args)?;
    Some(Pair {
        first,
        second,
        tail: rest,
        ordinal,
    })
}

impl<'a> Pair<'a> {
    /// Returns the number of additional commands already processed, including
    /// the second. Commit the cursor only through consumed entries.
    #[inline]
    pub(super) fn visit(self, stream: &mut &'a [u64], mut apply: impl FnMut(Edit)) -> u64 {
        apply(self.first);
        apply(self.second);
        let mut extra = 1u64;
        let mut rest = self.tail;
        *stream = rest;
        while (self.ordinal + extra) % 64 != 63 {
            let Some((op, words)) = next_command(&mut rest) else {
                break;
            };
            let Some(edit) = Edit::decode(op, words) else {
                break;
            };
            apply(edit);
            *stream = rest;
            extra += 1;
        }
        extra
    }
}

#[cfg(test)]
mod tests {
    use super::super::{BARRIER, CLOSE, COMPUTE_CONSTANTS, RESET, UPLOAD};
    use super::*;
    use std::sync::atomic::AtomicBool;

    fn emit(s: &mut Vec<u64>, op: u64, args: &[u64]) {
        s.push(op | ((args.len() as u64) << 16));
        s.extend_from_slice(args);
    }

    #[test]
    fn c30_cpu_opt_in_and_diagnostic_fallback() {
        for request in [None, Some(""), Some("1"), Some("true"), Some("0")] {
            assert_eq!(cpu_allowed(request, false), request == Some("1"));
            assert!(!cpu_allowed(request, true));
        }
    }

    #[test]
    fn c30_cpu_reprise_requires_all_four_and_cpu() {
        for mask in 0..16 {
            for policy in [None, Some("cpu"), Some("off"), Some("auto")] {
                for request in [None, Some("1"), Some("0"), Some("true")] {
                    for old in [false, true] {
                        let enabled = resume_allowed(request, policy, old, |name| {
                            mask & match name {
                                "UPLOAD" => 1,
                                "RETURN" => 2,
                                "STORAGE" => 4,
                                "DISPATCH" => 8,
                                _ => panic!("unexpected lane"),
                            } != 0
                        });
                        assert_eq!(
                            enabled,
                            mask == 15 && policy == Some("cpu") && request == Some("1") && !old
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn c30_cpu_mixed_edits_preserve_values_and_order() {
        let mut words = Vec::new();
        emit(&mut words, TABLE, &[(9 << 32) | 3, 25, 99]);
        emit(&mut words, TABLE, &[(9 << 32) | 1, 25, 777]);
        emit(&mut words, ROOT_VIEW, &[5 << 32, 0x1234, 97]);
        emit(&mut words, ROOT_VIEW, &[(8 << 32) | 1, 0, 0]);
        emit(&mut words, Plain::GRAPHICS_VIEW as u64, &[3, 67]);
        emit(&mut words, Plain::COMPUTE_VIEW as u64, &[3, 67]);
        emit(&mut words, Plain::COMPUTE_CONSTANT as u64, &[3, 111, 3]);
        emit(
            &mut words,
            Plain::GRAPHICS_CONSTANT as u64,
            &[3, u32::MAX as u64, 4],
        );
        emit(&mut words, Plain::GRAPHICS_CONSTANT as u64, &[3, 12, 4]);
        let mut tail = &words[..];
        let (op, args) = next_command(&mut tail).unwrap();
        let pair = pair(op, args, tail, 1).unwrap();
        let mut got = Vec::new();
        let mut state = crate::draw::State::default();
        let saved = pair.visit(&mut tail, |e| {
            e.apply(&mut state);
            got.push(e);
        });
        assert_eq!(saved, 8);
        assert!(tail.is_empty());
        assert_eq!(
            got,
            [
                Edit::Table(true, 9, 25, Some(99)),
                Edit::Table(true, 9, 25, None),
                Edit::View(false, 5, 0x1234, 97),
                Edit::View(true, 8, 0, 0),
                Edit::View(false, 3, 67, 0),
                Edit::View(true, 3, 67, 0),
                Edit::Constant(true, 3, 111, 3),
                Edit::Constant(false, 3, u32::MAX, 4),
                Edit::Constant(false, 3, 12, 4),
            ],
        );
    }

    #[test]
    fn c30_cpu_never_consumes_boundaries_or_truncated_edits() {
        let mut start = Vec::new();
        emit(&mut start, ROOT_VIEW, &[0, 2, 3]);
        for stop in [
            UPLOAD,
            BARRIER,
            RESET,
            CLOSE,
            Plain::DRAW as u64,
            Plain::SET_PIPELINE as u64,
            COMPUTE_CONSTANTS,
            Plain::WAIT_VALUE as u64,
            Plain::DISPATCH as u64,
            ROOT_VIEW,
            TABLE,
            65535,
        ] {
            let mut end = Vec::new();
            emit(&mut end, stop, &[ROOT_VIEW | (3 << 16)]);
            emit(&mut end, ROOT_VIEW, &[1, 2, 3]);
            assert!(pair(TABLE, &[0, 2, 3], &end, 1).is_none());
            let mut data = start.clone();
            data.extend_from_slice(&end);
            let mut rest = &data[..];
            let p = pair(TABLE, &[0, 2, 3], rest, 1).unwrap();
            assert_eq!(p.visit(&mut rest, |_| {}), 1);
            assert_eq!(rest, &end[..]);
        }
        assert!(pair(ROOT_VIEW, &[], &start, 1).is_none());
        assert!(pair(ROOT_VIEW, &[1, 2, 3], &[], 1).is_none());
    }

    #[test]
    fn c30_cpu_preserves_poll_boundaries_and_hostless_count() {
        let mut s = Vec::new();
        for i in 1..=191 {
            emit(&mut s, ROOT_VIEW, &[0, i, 0]);
        }
        let mut tail = &s[..];
        let mut calls = 0u64;
        let mut starts = Vec::new();
        let mut updates = Vec::new();
        while let Some((op, w)) = next_command(&mut tail) {
            calls += 1;
            starts.push(calls);
            let pair =
                pair(op, w, tail, calls).unwrap_or_else(|| panic!("unexpected singleton {calls}"));
            calls += pair.visit(&mut tail, |e| updates.push(e));
        }
        assert_eq!(calls, 191);
        assert_eq!(starts, [1, 64, 128]);
        assert!(pair(ROOT_VIEW, &[1, 2, 3], &s, 63).is_none());
        assert!(pair(ROOT_VIEW, &[1, 2, 3], &s, 127).is_none());
        for (i, update) in updates.iter().enumerate() {
            assert_eq!(*update, Edit::View(false, 0, i as u64 + 1, 0));
        }
        for skip in [false, true] {
            let result = super::super::translate(std::ptr::null(), &s, &AtomicBool::new(skip));
            assert_eq!(result, (191, false));
        }
    }
}
