//! Optional compact host updates for adjacent scalar setters. Values are
//! list-local. No pointers, handles, root state or resources survive a call.
use super::Plain;
use std::sync::{
    OnceLock,
    atomic::{AtomicU64, Ordering::Relaxed},
};

const WIDTH: usize = 16;
const CS: u64 = Plain::COMPUTE_CONSTANT as u64;
const GS: u64 = Plain::GRAPHICS_CONSTANT as u64;
static SAVED: AtomicU64 = AtomicU64::new(0);

#[inline]
pub(super) fn enabled() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| crate::c31_profile::selected("HNH_GPT_1931_CONSTANTS"))
}

pub(super) fn report() {
    if !enabled() {
        return;
    }
    static FRAMES: AtomicU64 = AtomicU64::new(0);
    if FRAMES.fetch_add(1, Relaxed) % 120 == 0 {
        tracing::info!(
            "hnh c31 constants cumulative merged={}",
            SAVED.load(Relaxed)
        );
    }
}

#[inline]
pub(super) fn record(extra: u64) {
    if extra != 0 {
        SAVED.fetch_add(extra, Relaxed);
    }
}

// Do not cross a shader stage, root slot, hole, duplicate offset, another
// operation, chunk boundary or the next abandonment poll. Commit the cursor
// only after the state callback returns. Never take a single setter here.
#[inline]
pub(super) fn combine<'a>(
    op: u64,
    args: &[u64],
    tail: &mut &'a [u64],
    ordinal: u64,
    mut submit: impl FnMut(bool, u32, &[u32], u32) -> bool,
) -> u64 {
    if !matches!(op, CS | GS) || ordinal % 64 == 63 {
        return 0;
    }
    let &[slot, value, offset] = args else {
        return 0;
    };
    if slot > u32::MAX as u64 || value > u32::MAX as u64 || offset >= 63 {
        return 0;
    }
    let limit = WIDTH
        .min(64 - (ordinal % 64) as usize)
        .min(64 - offset as usize);
    let mut values = [0; WIDTH];
    values[0] = value as u32;
    let mut n = 1;
    let mut next = *tail;
    while n < limit {
        // Every original scalar has one header and three words.
        let [header, target, val, off, rest @ ..] = next else {
            break;
        };
        if *header != ((3u64 << 16) | op)
            || *target != slot
            || *off != offset + n as u64
            || *val > u32::MAX as u64
        {
            break;
        }
        values[n] = *val as u32;
        n += 1;
        next = rest;
    }
    if n == 1 || !submit(op == CS, slot as u32, &values[..n], offset as u32) {
        return 0;
    }
    *tail = next;
    (n - 1) as u64
}
#[cfg(test)]
mod tests {
    use super::super::next_command;
    use super::*;
    fn emit(s: &mut Vec<u64>, op: u64, slot: u64, v: u64, off: u64) {
        s.extend_from_slice(&[(3 << 16) | op, slot, v, off]);
    }
    #[test]
    fn c31_constants_every_poll_boundary_and_value() {
        for begin in 1..=128u64 {
            for op in [GS, CS] {
                for off in 0..64 {
                    let mut s = vec![];
                    for k in 1..=20 {
                        emit(&mut s, op, 4, k, off + k);
                    }
                    let mut t = s.as_slice();
                    let expected = (64 - (begin % 64)).min(16).min(64 - off);
                    let n = combine(op, &[4, 0, off], &mut t, begin, |compute, slot, v, o| {
                        assert_eq!((compute, slot, o), (op == CS, 4, off as u32));
                        assert!(v.iter().copied().eq(0..expected as u32));
                        true
                    });
                    assert_eq!(n + 1, expected);
                    assert_eq!(t.len() + 4 * n as usize, s.len());
                }
            }
        }
    }
    #[test]
    fn c31_constants_barriers_and_wrong_targets() {
        for (op, slot, off) in [
            (CS, 0, 1),
            (GS, 1, 1),
            (GS, 0, 2),
            (GS, 0, 0),
            (65535, 0, 1),
        ] {
            let mut s = vec![];
            emit(&mut s, op, slot, 1, off);
            let mut t = s.as_slice();
            assert_eq!(
                combine(GS, &[0, 12, 0], &mut t, 1, |_, _, _, _| panic!()),
                0
            );
            assert_eq!(t, s.as_slice());
        }
    }
    #[test]
    fn c31_constants_no_commit_on_rejection_or_short_input() {
        let mut s = vec![];
        emit(&mut s, GS, 0, 1, 1);
        for n in 0..=4 {
            let mut t = &s[..n];
            assert_eq!(combine(GS, &[0, 12, 0], &mut t, 1, |_, _, _, _| false), 0);
            assert_eq!(t, &s[..n]);
        }
    }
    #[test]
    fn c31_constants_mixed_trace_matches_scalar_order() {
        let mut s = vec![];
        for k in 0..2048 {
            let op = if k % 17 == 0 {
                65535
            } else if k % 11 < 5 {
                CS
            } else {
                GS
            };
            emit(&mut s, op, k / 7 % 4, k * 103, k % 12);
        }
        let mut t = s.as_slice();
        let mut calls = 0;
        let mut out = vec![];
        let mut merged = 0;
        while let Some((op, w)) = next_command(&mut t) {
            calls += 1;
            let n = combine(op, w, &mut t, calls, |cs, slot, v, off| {
                for (i, &item) in v.iter().enumerate() {
                    emit(
                        &mut out,
                        if cs { CS } else { GS },
                        slot as u64,
                        item as u64,
                        off as u64 + i as u64,
                    );
                }
                true
            });
            if n == 0 {
                emit(&mut out, op, w[0], w[1], w[2]);
            }
            merged += n;
            calls += n;
        }
        assert_eq!(calls, 2048);
        assert!(merged > 0);
        assert_eq!(out, s);
    }
}
