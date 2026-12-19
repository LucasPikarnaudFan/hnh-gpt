//! Experimental C32 translation of consecutive list-local root edits.
//! Keep all setter effects, including duplicate table fills and empty blocks.
use super::{COMPUTE_CONSTANTS, GRAPHICS_CONSTANTS, SHARD, SHARDS, c30, next_command};
use std::sync::{
    OnceLock,
    atomic::{AtomicU64, Ordering::Relaxed},
};

fn allowed(request: Option<&str>, sched: bool, old: bool, diagnostics: bool, fine: bool) -> bool {
    request == Some("1") && sched && !old && !diagnostics && !fine
}

#[inline]
pub(super) fn enabled() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| {
        let request = std::env::var("LARP_HNH_C32_LISTS").ok();
        request.is_some()
            && allowed(
                request.as_deref(),
                super::c32_enabled(),
                c30::enabled() || super::c31_constants::enabled(),
                cfg!(feature = "diagnostics"),
                larp_tracy::fine(),
            )
    })
}

#[repr(align(64))]
struct Saved(AtomicU64);
static SAVED: [Saved; SHARDS] = [const { Saved(AtomicU64::new(0)) }; SHARDS];
pub(super) fn record(extra: u64) {
    SAVED[SHARD.get()].0.fetch_add(extra, Relaxed);
}
pub(super) fn saved() -> u64 {
    SAVED
        .iter()
        .fold(0u64, |sum, s| sum.wrapping_add(s.0.load(Relaxed)))
}

/// A single root followed by a boundary stays on the original path.
/// This header filter never consumes the next command. Full validation
/// stays inside visit, including payload length and abandonment limits.
#[inline]
pub(super) fn pair(op: u64, stream: &[u64]) -> bool {
    use super::{Plain, ROOT_VIEW, TABLE};
    const MASK: u64 = (1 << ROOT_VIEW)
        | (1 << TABLE)
        | (1 << COMPUTE_CONSTANTS)
        | (1 << GRAPHICS_CONSTANTS)
        | (1 << (Plain::COMPUTE_VIEW as u64))
        | (1 << (Plain::GRAPHICS_VIEW as u64))
        | (1 << (Plain::COMPUTE_CONSTANT as u64))
        | (1 << (Plain::GRAPHICS_CONSTANT as u64));
    let Some(&head) = stream.first() else {
        return false;
    };
    let second = head & 0xffff;
    (op | second) < 64 && ((MASK >> op) & (MASK >> second) & 1) != 0
}

// The only new shape is inline storage from constants() / pack_command().
// No borrowed block escapes the call to state.set_constants.
pub(super) enum Edit<'a> {
    Short(c30::Edit),
    Block(bool, u32, &'a [u32], u32),
}

#[inline]
pub(super) fn decode(op: u64, words: &[u64]) -> Option<Edit<'_>> {
    if !matches!(op, COMPUTE_CONSTANTS | GRAPHICS_CONSTANTS) {
        return c30::Edit::decode(op, words).map(Edit::Short);
    }
    let &[flags, count, ref payload @ ..] = words else {
        return None;
    };
    if count > 64 || payload.len() != (count as usize).div_ceil(2) {
        return None;
    }
    // SAFETY: pack_command copies initialized u32 values into an aligned u64
    // slice in native byte order. The exact length check excludes padding,
    // oversized/truncated arrays and any read past this command. Empty
    // slices also supply a non-null, suitably aligned pointer.
    let values =
        unsafe { std::slice::from_raw_parts(payload.as_ptr().cast::<u32>(), count as usize) };
    Some(Edit::Block(
        op == COMPUTE_CONSTANTS,
        flags as u32,
        values,
        (flags >> 32) as u32,
    ))
}

impl Edit<'_> {
    #[inline]
    fn apply(self, state: &mut crate::draw::State) {
        match self {
            Self::Short(e) => e.apply(state),
            Self::Block(compute, slot, values, offset) => {
                state.set_constants(compute, slot, values, offset)
            }
        }
    }

    /// The caller enters only after the abandonment check and with a host.
    /// No pre-scan. An unrecognized command remains for the outer loop.
    #[inline]
    pub(super) fn visit(
        self,
        stream: &mut &[u64],
        ordinal: u64,
        state: &mut crate::draw::State,
    ) -> u64 {
        self.apply(state);
        let mut extra = 0;
        let mut rest = *stream;
        let limit = 63 - (ordinal % 64);
        while extra < limit {
            let Some(&head) = rest.first() else {
                break;
            };
            if (head >> 16) >= rest.len() as u64 {
                break;
            }
            let Some((op, args)) = next_command(&mut rest) else {
                break;
            };
            let Some(edit) = decode(op, args) else {
                break;
            };
            edit.apply(state);
            *stream = rest;
            extra += 1;
        }
        extra
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn c32_lists_legacy_trace_and_disabled_are_exclusive() {
        for value in [None, Some("1"), Some("0"), Some("true"), Some("")] {
            for mask in 0..16 {
                assert_eq!(
                    allowed(
                        value,
                        mask & 1 != 0,
                        mask & 2 != 0,
                        mask & 4 != 0,
                        mask & 8 != 0
                    ),
                    value == Some("1") && mask == 1
                );
            }
        }
    }
    #[test]
    fn c32_lists_reject_truncated_or_oversized_blocks() {
        for op in [COMPUTE_CONSTANTS, GRAPHICS_CONSTANTS] {
            for args in [
                &[][..],
                &[0],
                &[0, 1],
                &[0, 0, 9],
                &[0, 3, 7],
                &[0, u64::MAX, 8],
            ] {
                assert!(decode(op, args).is_none());
            }
            let mut large = [0; 35];
            large[1] = 65;
            assert!(decode(op, &large).is_none());
            for n in 0..=64usize {
                let mut words = vec![0u64; 2 + n.div_ceil(2)];
                words[1] = n as u64;
                let Some(Edit::Block(_, _, block, _)) = decode(op, &words) else {
                    panic!()
                };
                assert_eq!(block.len(), n);
            }
        }
    }
}
